//! Narrow source first same-day own Tree login document transaction.
//! Detached only; no general document-write API, dispatch or module registration.
use super::{
    AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    StoreError,
};
use crate::world_tree_login::WorldTreeLoginWrite;
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const RECORD_LIMIT: usize = 33_554_432;
type IndexedRole = (u16, String, u16, String, String);

fn current_world<Q: Queryable>(sql: &mut Q, locked: bool) -> Result<(i64, Value), StoreError> {
    let statement = if locked {
        "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE"
    } else {
        "SELECT revision,globals_json FROM cn100_world WHERE singleton=1"
    };
    let (revision, raw): (i64, String) = sql
        .query_first(statement)
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    // The world revision and exact global image are the existing CAS token,
    // never an independent player-state lookup or output.
    if revision <= 0 || raw.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if !globals.is_object() {
        return Err(StoreError::InvalidRecord);
    }
    Ok((revision, globals))
}

fn current_own_account<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<AccountRecord, StoreError> {
    if owner.is_empty() {
        return Err(StoreError::InvalidRecord);
    }
    let statement = if locked {
        "SELECT account_id,snapshot_json FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner FOR UPDATE"
    } else {
        "SELECT account_id,snapshot_json FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner"
    };
    let (indexed, raw): (String, String) = sql
        .exec_first(statement, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if raw.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    let row: AccountRecord = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if indexed != owner || row.id != indexed {
        return Err(StoreError::RevisionConflict);
    }
    Ok(row)
}

fn current_own_single_role<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<CharacterRecord, StoreError> {
    // Source proof and existing planner admit the single ordinary physical
    // role scope only. Aggregate count rejects any wider physical roster
    // without fetching its payload.
    let total: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    if total != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let statement = if locked {
        "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 FOR UPDATE"
    } else {
        "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0"
    };
    let (id, indexed_owner, slot, name, raw): IndexedRole = sql
        .exec_first(statement, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if raw.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if id == 0
        || indexed_owner != owner
        || slot != 0
        || row.id != id
        || row.account_id != indexed_owner
        || row.slot != slot
        || row.name != name
        || row.level != 1
        || row.job != 2
        || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(row)
}

fn same_account(a: &AccountRecord, b: &AccountRecord) -> bool {
    a.id == b.id
        && a.created == b.created
        && a.password_hash == b.password_hash
        && a.other == b.other
}

impl NativeMysqlStore {
    /// Dedicated read-only RR source owner proof, not the generic
    /// account_snapshot all-role query. Actual game endpoint/current
    /// selection and config/day/week are checked by the private caller.
    pub(crate) fn world_tree_owner_snapshot(
        &self,
        owner: &str,
    ) -> Result<NativeAccountSnapshot, StoreError> {
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, globals) = current_world(&mut tx, false)?;
        let account = current_own_account(&mut tx, owner, false)?;
        let role = current_own_single_role(&mut tx, owner, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters: vec![role],
        })
    }

    pub(crate) fn commit_world_tree_login_current(
        &self,
        opaque: WorldTreeLoginWrite,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let expected = parts.expected;
        let snapshot = parts.snapshot;
        let document = parts.next;
        if snapshot.characters.len() != 1
            || snapshot.revision <= 0
            || !document.is_object()
            || snapshot
                .characters
                .iter()
                .any(|r| r.account_id != snapshot.account.id || r.id == 0)
        {
            return Err(StoreError::InvalidRecord);
        }
        let next = expected
            .revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = crate::source_state_json::state(&document)?;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // Existing world → exact document → own indexed physical lock order;
        // world serializes ordinary roster writes. Never update other rows.
        let (revision, globals) = current_world(&mut tx, true)?;
        if revision != snapshot.revision || globals != snapshot.globals {
            return Err(StoreError::RevisionConflict);
        }
        let stored: Option<(i64, String)> = tx.query_first(
            "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE",
        ).map_err(|_| StoreError::Unavailable)?;
        match (&stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {}
            (Some((revision, raw)), Some(prior))
                if *revision == expected.revision && *revision > 0 =>
            {
                if raw.len() > RECORD_LIMIT {
                    return Err(StoreError::InvalidRecord);
                }
                let value: Value =
                    serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
                if value != *prior {
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        let account = current_own_account(&mut tx, &snapshot.account.id, true)?;
        if !same_account(&account, &snapshot.account) {
            return Err(StoreError::RevisionConflict);
        }
        let role = current_own_single_role(&mut tx, &snapshot.account.id, true)?;
        if snapshot.characters.as_slice() != std::slice::from_ref(&role) {
            return Err(StoreError::RevisionConflict);
        }
        match stored {
            None => {
                tx.exec_drop(
                    "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload},
                ).map_err(|error| match error {
                    mysql::Error::MySqlError(error) if error.code == 1062 => StoreError::RevisionConflict,
                    _ => StoreError::Unavailable,
                })?;
            }
            Some((revision, raw)) => {
                tx.exec_drop(
                    "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
                    params!{"payload"=>&payload,"revision"=>revision,"raw"=>raw},
                ).map_err(|_| StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(JourneyDocument {
            revision: next,
            document: Some(document),
        })
    }
}
