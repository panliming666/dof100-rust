//! Narrow source natural HoneyTime document transaction. No general account/mail
//! grant API: only the opaque source-proven exact first own-role planner.
use super::{
    AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    StoreError,
};
use crate::honey_first_claim::{HoneyCommittedCredit, HoneyCredit, HoneyWrite};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const RECORD_LIMIT: usize = 33_554_432;

impl NativeMysqlStore {
    /// Fresh dedicated RR owner read for this exact singleton fixture.
    /// Aggregate counts precede any payload read; no other account/role
    /// row is retrieved. Full own state is retained only for existing CAS.
    pub(crate) fn honey_first_owner_snapshot(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<NativeAccountSnapshot, StoreError> {
        if owner.is_empty() || selected == 0 {
            return Err(StoreError::InvalidRecord);
        }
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
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let roles: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if accounts != 1 || roles != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (revision, raw): (i64, Option<String>) = tx
            .query_first("SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 THEN globals_json ELSE NULL END FROM cn100_world WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if revision < 0 || raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if !globals.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        let (indexed, raw): (String, Option<String>) = tx.exec_first(
            "SELECT account_id,CASE WHEN OCTET_LENGTH(snapshot_json)<=:limit THEN snapshot_json ELSE NULL END FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
            params!{"owner"=>owner,"limit"=>RECORD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let account: AccountRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if indexed != owner || account.id != owner {
            return Err(StoreError::RevisionConflict);
        }
        let (id, indexed, slot, name, raw): (u16,String,u16,String,Option<String>) = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=:limit THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner,"limit"=>RECORD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != selected
            || indexed != owner
            || slot != 0
            || row.id != id
            || row.account_id != indexed
            || row.slot != slot
            || row.name != name
            || row.job != 2
            || row.level != 1
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters: vec![row],
        })
    }
    /// Read only the existing exact shared document key. An oversized
    /// row must fail (not look absent or become a new insert).
    pub(crate) fn honey_first_document(&self) -> Result<JourneyDocument, StoreError> {
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let row: Option<(i64, Option<String>)> = conn.query_first(
            "SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 THEN payload ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'"
        ).map_err(|_|StoreError::Unavailable)?;
        match row {
            None => Ok(JourneyDocument {
                revision: 0,
                document: None,
            }),
            Some((revision, Some(raw))) if revision > 0 && raw.len() <= RECORD_LIMIT => {
                let document: Value =
                    serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
                if !document.is_object() {
                    return Err(StoreError::InvalidRecord);
                }
                Ok(JourneyDocument {
                    revision,
                    document: Some(document),
                })
            }
            _ => Err(StoreError::InvalidRecord),
        }
    }

    pub(crate) fn commit_honey_credit_current(
        &self,
        opaque: HoneyCredit,
    ) -> Result<HoneyCommittedCredit, StoreError> {
        let (write, advance) = opaque.into_parts();
        let document = self.commit_honey_first_current(write)?;
        Ok(HoneyCommittedCredit::committed(document, advance))
    }

    pub(crate) fn commit_honey_first_current(
        &self,
        opaque: HoneyWrite,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let expected = parts.expected;
        let snapshot = parts.snapshot;
        let document = parts.next;
        if snapshot.characters.len() != 1
            || snapshot.revision < 0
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
        if payload.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // Same lock order as existing world/physical writes; never update
        // world, account or role rows for this source document-only grant.
        let (revision, raw): (i64, Option<String>) = tx
            .query_first(
                "SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 THEN globals_json ELSE NULL END FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if revision != snapshot.revision || globals != snapshot.globals {
            return Err(StoreError::RevisionConflict);
        }
        // Validate and lock the exact prior document row before indexed
        // owner rows, in the existing world -> document -> physical order.
        // Preserve its original raw value as an additional update predicate.
        let stored: Option<(i64,Option<String>)> = tx.query_first(
            "SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 THEN payload ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE",
        ).map_err(|_|StoreError::Unavailable)?;
        let stored = match stored {
            None => None,
            Some((revision, Some(raw))) if raw.len() <= RECORD_LIMIT => Some((revision, raw)),
            Some(_) => return Err(StoreError::InvalidRecord),
        };
        match (&stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {}
            (Some((revision, raw)), Some(prior))
                if *revision == expected.revision && *revision > 0 =>
            {
                if raw.len() > 33_554_432 {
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
        let account_count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if account_count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let physical_account: Option<(String,Option<String>)> = tx.exec_first(
            "SELECT account_id,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 THEN snapshot_json ELSE NULL END FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner FOR UPDATE",
            params!{"owner"=>&snapshot.account.id},
        ).map_err(|_| StoreError::Unavailable)?;
        let (account_id, raw) = physical_account.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let current: AccountRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if account_id != snapshot.account.id
            || current.id != snapshot.account.id
            || current.created != snapshot.account.created
            || current.password_hash != snapshot.account.password_hash
            || current.other != snapshot.account.other
        {
            return Err(StoreError::RevisionConflict);
        }
        // The proven singleton roster is checked using aggregate metadata,
        // never reading any unrelated account or character payload. The
        // world lock serializes all existing ordinary roster writers.
        let count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let own = &snapshot.characters[0];
        let physical:Option<(u16,String,u16,String,Option<String>)>=tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner FOR UPDATE",
            params!{"id"=>own.id,"owner"=>&snapshot.account.id},
        ).map_err(|_|StoreError::Unavailable)?;
        let (id, owner, slot, name, raw) = physical.ok_or(StoreError::RevisionConflict)?;
        let raw = raw.ok_or(StoreError::InvalidRecord)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let role: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != own.id
            || owner != own.account_id
            || slot != own.slot
            || name != own.name
            || role != *own
        {
            return Err(StoreError::RevisionConflict);
        }
        match stored {
            None => {
                tx.exec_drop(
                    "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload},
                ).map_err(|error|match error{
                    mysql::Error::MySqlError(error) if error.code==1062=>StoreError::RevisionConflict,
                    _=>StoreError::Unavailable,
                })?;
            }
            Some((revision, raw)) => {
                tx.exec_drop(
                    "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND BINARY payload=BINARY :raw",
                    params!{"payload"=>&payload,"revision"=>revision,"raw"=>raw},
                ).map_err(|_|StoreError::Unavailable)?;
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
