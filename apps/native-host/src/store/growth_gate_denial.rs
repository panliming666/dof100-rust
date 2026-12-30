//! A154 read-only exact own primary role for an already authenticated current
//! command. No unrelated role payload, new admission, or mutation.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use crate::growth_gate_denial::DenialOwnerView;
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};

const RECORD_LIMIT: usize = 33_554_432;

impl NativeMysqlStore {
    pub(crate) fn growth_denial_owner_view(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<DenialOwnerView, StoreError> {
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
        // Inspect only this account's registration predicate, not the
        // unrelated registration payload or other world/account data.
        let (revision, world_type, growth_type, registered): (i64, String, Option<String>, u8) = tx
            .exec_first(
                "SELECT revision,JSON_TYPE(globals_json),JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong')),JSON_CONTAINS_PATH(globals_json,'one',CONCAT('$.BladeSong.',JSON_QUOTE(:owner))) FROM cn100_world WHERE singleton=1",
                params! {"owner" => owner},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if revision <= 0
            || world_type != "OBJECT"
            || growth_type.as_deref().is_some_and(|kind| kind != "OBJECT")
            || registered != 0
        {
            return Err(StoreError::RevisionConflict);
        }
        // The actual original scope has one role. Aggregate count only;
        // reject wider rosters without fetching any other role payload.
        let count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed, saved_id, saved_type): (String, Option<String>, Option<String>) = tx
            .exec_first(
                "SELECT account_id,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id')) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
                params! {"owner" => owner},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
        if indexed != owner
            || saved_id.as_deref() != Some(owner)
            || saved_type.as_deref() != Some("STRING")
        {
            return Err(StoreError::RevisionConflict);
        }
        let (id, account, slot, name, raw): (u16, String, u16, String, String) = tx
            .exec_first(
                "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE character_id=:selected AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
                params! {"selected" => selected, "owner" => owner},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != selected
            || account != owner
            || slot != 0
            || row.id != id
            || row.account_id != account
            || row.slot != slot
            || row.name != name
        {
            return Err(StoreError::RevisionConflict);
        }
        row.state()?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(DenialOwnerView {
            revision,
            account_id: indexed,
            row,
        })
    }
}
