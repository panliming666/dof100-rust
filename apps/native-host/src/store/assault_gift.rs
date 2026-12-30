//! Narrow source daily gift document transaction. No general account/mail
//! grant API: only the opaque source-proven exact first own-role planner.
//! The supported physical scope is exactly two generated own ordinary rows;
//! other physical rosters remain closed without reading foreign payloads.
mod attachment;

use super::{
    AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    StoreError,
};
use crate::assault_gift_claim::AssaultGiftWrite;
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

type PhysicalRole = (u16, String, u16, String, i64, String);
const DOCUMENT_LIMIT: usize = 33_554_432;

fn exact_world<Q: Queryable>(sql: &mut Q, locked: bool) -> Result<(i64, Value), StoreError> {
    let statement = if locked {
        "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE"
    } else {
        "SELECT revision,globals_json FROM cn100_world WHERE singleton=1"
    };
    let (revision, raw): (i64, String) = sql
        .query_first(statement)
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    if raw.len() > DOCUMENT_LIMIT || revision < 0 {
        return Err(StoreError::InvalidRecord);
    }
    let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if !globals.is_object() {
        return Err(StoreError::InvalidRecord);
    }
    Ok((revision, globals))
}

fn exact_own_account<Q: Queryable>(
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
    let found: Option<(String, String)> = sql
        .exec_first(statement, params! {"owner" => owner})
        .map_err(|_| StoreError::Unavailable)?;
    let (indexed, raw) = found.ok_or(StoreError::RevisionConflict)?;
    if raw.len() > DOCUMENT_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    let account: AccountRecord =
        serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if indexed != owner || account.id != owner {
        return Err(StoreError::RevisionConflict);
    }
    Ok(account)
}

/// Aggregate global count before own indexed reads. Both actual own slots
/// are then required and compared against their indexed identities and full
/// JSON. Consequently exactly two own physical rows is also the complete
/// supported scope, without fetching any unrelated role payload.
fn exact_own_two_roles<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
    locked: bool,
) -> Result<Vec<CharacterRecord>, StoreError> {
    let count: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidRecord)?;
    if count != 2 {
        return Err(StoreError::RevisionConflict);
    }
    let statement = if locked {
        "SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=:slot FOR UPDATE"
    } else {
        "SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=:slot"
    };
    let mut rows = Vec::with_capacity(2);
    let mut prior_order = None;
    for slot in [0u16, 1] {
        let found: Option<PhysicalRole> = sql
            .exec_first(statement, params! {"owner" => owner, "slot" => slot})
            .map_err(|_| StoreError::Unavailable)?;
        let (indexed_id, indexed_owner, indexed_slot, indexed_name, ordinal, raw) =
            found.ok_or(StoreError::RevisionConflict)?;
        // The prior full-role read ordered by ordinal_value,character_id.
        // Preserve its exact admitted slot0→slot1 physical ordering without
        // reading any foreign payload or requiring a guessed absolute ordinal.
        let order = (ordinal, indexed_id);
        if prior_order.is_some_and(|previous| previous >= order) {
            return Err(StoreError::RevisionConflict);
        }
        prior_order = Some(order);
        if raw.len() > DOCUMENT_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if indexed_id == 0
            || indexed_owner != owner
            || indexed_slot != slot
            || row.id != indexed_id
            || row.account_id != indexed_owner
            || row.slot != indexed_slot
            || row.name != indexed_name
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        rows.push(row);
    }
    if rows[0].id == rows[1].id {
        return Err(StoreError::RevisionConflict);
    }
    Ok(rows)
}

impl NativeMysqlStore {
    /// Dedicated read-only repeatable-read own view for the verified isolated
    /// two-role A027 scope. No foreign account or character payload is read.
    pub(crate) fn assault_gift_owner_snapshot(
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
        let (revision, globals) = exact_world(&mut tx, false)?;
        let account = exact_own_account(&mut tx, owner, false)?;
        let characters = exact_own_two_roles(&mut tx, owner, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters,
        })
    }

    pub(crate) fn commit_assault_gift_current(
        &self,
        opaque: AssaultGiftWrite,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let expected = parts.expected;
        let snapshot = parts.snapshot;
        let document = parts.next;
        if snapshot.characters.len() != 2
            || snapshot.revision < 0
            || !document.is_object()
            || snapshot.characters[0].id == snapshot.characters[1].id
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
        // World -> exact document -> indexed own physical rows. The world
        // lock serializes existing ordinary roster writers. The only write
        // remains the opaque source gift document, never a role or account.
        let (revision, globals) = exact_world(&mut tx, true)?;
        if revision != snapshot.revision || globals != snapshot.globals {
            return Err(StoreError::RevisionConflict);
        }
        let stored: Option<(i64, String)> = tx
            .query_first(
                "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?;
        match (&stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {}
            (Some((revision, raw)), Some(prior))
                if *revision == expected.revision && *revision > 0 =>
            {
                if raw.len() > DOCUMENT_LIMIT {
                    return Err(StoreError::InvalidRecord);
                }
                let current: Value =
                    serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
                if current != *prior {
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        let current = exact_own_account(&mut tx, &snapshot.account.id, true)?;
        if current.id != snapshot.account.id
            || current.created != snapshot.account.created
            || current.password_hash != snapshot.account.password_hash
            || current.other != snapshot.account.other
        {
            return Err(StoreError::RevisionConflict);
        }
        if exact_own_two_roles(&mut tx, &snapshot.account.id, true)? != snapshot.characters {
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
