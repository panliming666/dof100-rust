//! Detached A051 current-own indexed read-only role proof.
//! No world/auction/Festival/race/history record, credentials, other
//! account/role payload, write, activity admission or generic access.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
const RECORD_LIMIT: usize = 33_554_432;
#[derive(Clone, PartialEq)]
pub(crate) struct KnightOwnerRead {
    pub(crate) account_id: String,
    pub(crate) row: CharacterRecord,
}
impl NativeMysqlStore {
    pub(crate) fn knight_history_owner_read(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<KnightOwnerRead, StoreError> {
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
        // Only one actual same-own role in the fixture. No global count or
        // world projection; no payload from a different account or role.
        let role_count:u64=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        if role_count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed,saved_id,saved_type):(String,Option<String>,Option<String>)=tx.exec_first(
            "SELECT account_id,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id')) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
            params!{"owner"=>owner}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if indexed != owner
            || saved_id.as_deref() != Some(owner)
            || saved_type.as_deref() != Some("STRING")
        {
            return Err(StoreError::RevisionConflict);
        }
        let (id,account,slot,name,raw):(u16,String,u16,String,String)=tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE character_id=:selected AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND OCTET_LENGTH(snapshot_json)<=:limit",
            params!{"selected"=>selected,"owner"=>owner,"limit"=>RECORD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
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
        Ok(KnightOwnerRead {
            account_id: indexed,
            row,
        })
    }
}
