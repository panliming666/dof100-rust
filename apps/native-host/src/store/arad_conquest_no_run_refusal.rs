//! Detached F189 read-only current-own physical role and Arad account.
//! Only one fresh ordinary generated owner/role; aggregate metadata and
//! own indexed row/own AdventureAccounts member. Never fetch credentials,
//! another account payload, or full globals; no write or run/claim API.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;
const ROLE_LIMIT: usize = 33_554_432;
const OWN_ARAD_LIMIT: usize = 1_048_576;
type OwnAradMeta = (
    i64,
    String,
    Option<String>,
    Option<u64>,
    Option<String>,
    Option<u64>,
);
#[derive(Clone, PartialEq)]
pub(crate) struct ConquestOwnerRead {
    pub(crate) revision: i64,
    pub(crate) account_id: String,
    pub(crate) row: CharacterRecord,
    pub(crate) adventure: Value,
}
impl NativeMysqlStore {
    pub(crate) fn conquest_no_run_owner_read(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<ConquestOwnerRead, StoreError> {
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
        // Only the actual proven singleton isolated ordinary shape. Other
        // accounts/roles fail closed before any payload fetch.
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
            params!{"selected"=>selected,"owner"=>owner,"limit"=>ROLE_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if raw.len() > ROLE_LIMIT {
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
        // SQL validates only the root/own key types and current revision.
        // JSON_QUOTE protects the exact indexed own field without a dynamic
        // query or any unrelated account content.
        let (revision,root,account_kind,count,own_kind,size):OwnAradMeta=tx.exec_first(
            "SELECT revision,JSON_TYPE(globals_json),JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts')),JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AdventureAccounts')),JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner)))),OCTET_LENGTH(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner)))) FROM cn100_world WHERE singleton=1",
            params!{"owner"=>owner}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        if revision <= 0
            || root != "OBJECT"
            || account_kind.as_deref() != Some("OBJECT")
            || count != Some(1)
            || own_kind.as_deref() != Some("OBJECT")
            || !size.is_some_and(|s| s > 0 && s <= OWN_ARAD_LIMIT as u64)
        {
            return Err(StoreError::RevisionConflict);
        }
        let raw:String=tx.exec_first(
            "SELECT JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))) FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner))))<=:limit",
            params!{"owner"=>owner,"revision"=>revision,"limit"=>OWN_ARAD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if raw.len() > OWN_ARAD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let adventure: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if !adventure.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(ConquestOwnerRead {
            revision,
            account_id: indexed,
            row,
            adventure,
        })
    }
}
