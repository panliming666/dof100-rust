//! Disjoint A139 eventual store boundary only. It is not registered in
//! store.rs or invoked by game.rs in this candidate. Current endpoint/C4
//! and validated isolated source activity checks remain the caller's duty.
//! Lock exactly the existing world → auction document → own rows order.
//! No role/world changes; unknown commit outcome is never retried here.
use super::{
    AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
    StoreError,
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

pub(crate) struct PreparedWeeklyMissionLogin {
    pub(crate) document: JourneyDocument,
    pub(crate) body: [u8; 225],
    pub(crate) wrote: bool,
}

impl NativeMysqlStore {
    /// Re-run the pure source plan on the exact authoritative physical owner
    /// and matching document under the original world lock. The supplied
    /// snapshots are immutable compare tokens, not authorization and not a
    /// precomputed arbitrary JSON mutation. No new source login, claim, or
    /// reward can be inferred from this storage boundary.
    pub(crate) fn commit_weekly_mission_login(
        &self,
        expected: &NativeAccountSnapshot,
        row: &CharacterRecord,
        expected_document: &JourneyDocument,
        now: i64,
    ) -> Result<PreparedWeeklyMissionLogin, StoreError> {
        let invalid = || StoreError::InvalidRecord;
        if expected.account.id != row.account_id
            || expected.characters.as_slice() != std::slice::from_ref(row)
            || !(0..=253_402_250_399).contains(&now)
        {
            return Err(invalid());
        }
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        if revision != expected.revision || globals != expected.globals {
            return Err(StoreError::RevisionConflict);
        }
        let stored: Option<(i64, String)> = tx
            .query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
            .map_err(|_|StoreError::Unavailable)?;
        let document = match stored {
            None => JourneyDocument {
                revision: 0,
                document: None,
            },
            Some((revision, raw)) => {
                if revision <= 0 || raw.len() > 33_554_432 {
                    return Err(invalid());
                }
                JourneyDocument {
                    revision,
                    document: Some(serde_json::from_str(&raw).map_err(|_| invalid())?),
                }
            }
        };
        if document != *expected_document {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed_account, raw_account): (String,String) = tx
            .exec_first(
                "SELECT account_id,snapshot_json FROM cn100_accounts WHERE BINARY account_id=BINARY :owner FOR UPDATE",
                params! {"owner"=>&row.account_id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let account: AccountRecord = serde_json::from_str(&raw_account).map_err(|_| invalid())?;
        if indexed_account != expected.account.id
            || account.id != indexed_account
            || account.id != expected.account.id
            || account.created != expected.account.created
            || account.password_hash != expected.account.password_hash
            || account.other != expected.account.other
        {
            return Err(StoreError::RevisionConflict);
        }
        // Only the necessary current owner's rows are read. Fixed indexed
        // fields are independently checked against physical source JSON.
        let rows: Vec<(u16, String, u16, String, String)> = tx
            .exec(
                "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE BINARY account_id=BINARY :owner ORDER BY ordinal_value,character_id FOR UPDATE",
                params!{"owner"=>&row.account_id},
            )
            .map_err(|_|StoreError::Unavailable)?;
        if rows.len() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (id, owner, slot, name, raw_role) = rows.into_iter().next().ok_or_else(invalid)?;
        let actual: CharacterRecord = serde_json::from_str(&raw_role).map_err(|_| invalid())?;
        if actual.id != id
            || actual.account_id != owner
            || actual.slot != slot
            || actual.name != name
            || actual != *row
        {
            return Err(StoreError::RevisionConflict);
        }
        let actual_snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters: vec![actual.clone()],
        };
        let candidate =
            crate::weekly_mission_login::plan_login(&actual_snapshot, &actual, &document, now)?;
        // Only the actual source first-day and same-day scope is live.
        // Later-day core modeling is not a durable write entitlement.
        if candidate.body[97] != 1 {
            return Err(invalid());
        }
        crate::weekly_mission_login::current_view(&actual_snapshot, &actual, &document, now)?;
        let wrote = candidate.changed_document.is_some();
        let saved = if let Some(payload) = candidate.changed_document {
            let next = document.revision.checked_add(1).ok_or_else(invalid)?;
            let raw = crate::source_state_json::state(&payload)?;
            if document.revision == 0 {
                tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",params!{"payload"=>&raw})
                    .map_err(|e|match e {mysql::Error::MySqlError(e) if e.code==1062=>StoreError::RevisionConflict,_=>StoreError::Unavailable})?;
            } else {
                tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:expected",params!{"payload"=>&raw,"expected"=>document.revision})
                    .map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            JourneyDocument {
                revision: next,
                document: Some(payload),
            }
        } else {
            document
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(PreparedWeeklyMissionLogin {
            document: saved,
            body: candidate.body,
            wrote,
        })
    }
}
