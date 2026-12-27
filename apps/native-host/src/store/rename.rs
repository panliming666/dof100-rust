use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

impl NativeMysqlStore {
    /// Original roster CAS and global ordinal name collision check, under
    /// the same world lock as creation and other physical role changes.
    pub(crate) fn rename_character(
        &self,
        owner: &str,
        expected: &[CharacterRecord],
        request: &crate::character_rename::RenameRequest,
        now: i64,
    ) -> Result<Option<NativeAccountSnapshot>, StoreError> {
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw_globals): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let Some(raw_account): Option<String> = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?
        else {
            return Ok(None);
        };
        let account: AccountRecord =
            serde_json::from_str(&raw_account).map_err(|_| StoreError::InvalidRecord)?;
        if account.id != owner || revision < 0 {
            return Err(StoreError::InvalidRecord);
        }
        let all = roles::read_roles(&mut tx)?;
        let mut roster: Vec<_> = all
            .iter()
            .filter(|row| row.account_id == owner)
            .cloned()
            .collect();
        roster.sort_by_key(|row| row.slot);
        if roster.as_slice() != expected
            || !request
                .new
                .valid_rename_name()
                .map_err(|_| StoreError::InvalidRecord)?
        {
            return Ok(None);
        }
        let index = usize::from(request.index);
        let Some(old) = roster.get(index) else {
            return Ok(None);
        };
        let Some(renamed) = crate::character_rename::plan(old, request, now)? else {
            return Ok(None);
        };
        if roles::name_taken(&all, &renamed.name, now)? {
            return Ok(None);
        }
        let mut globals: Value =
            serde_json::from_str(&raw_globals).map_err(|_| StoreError::InvalidRecord)?;
        let prior = globals.clone();
        // Do not normalize arbitrary older wallets or role mirrors. The
        // verified source SaveFile zero-ledger initialization is the only
        // permitted unrelated global adjustment in this ordinary scope.
        let wallets = globals
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        let mut missing = std::collections::BTreeSet::new();
        for row in &all {
            let cera = row
                .state()?
                .get("cera")
                .and_then(Value::as_i64)
                .ok_or(StoreError::InvalidRecord)?;
            if let Some(balance) = wallets.get(&row.account_id) {
                if balance.as_i64() != Some(cera) || !(0..=i64::from(i32::MAX)).contains(&cera) {
                    return Err(StoreError::InvalidRecord);
                }
            } else if cera == 0 {
                missing.insert(row.account_id.clone());
            } else {
                return Err(StoreError::InvalidRecord);
            }
        }
        for account in missing {
            wallets.insert(account, json!(0));
        }
        crate::legacy_fixed::preserve_globals(&prior, &globals)?;
        let raw:String=tx.exec_first("SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND slot_value=:slot",
            params!{"id"=>old.id,"owner"=>owner,"slot"=>old.slot}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        let mut row_json: Value =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        row_json["Name"] = json!(renamed.name);
        row_json["StateJson"] = json!(renamed.state_json);
        let verify: CharacterRecord =
            serde_json::from_value(row_json.clone()).map_err(|_| StoreError::InvalidRecord)?;
        if verify != renamed {
            return Err(StoreError::InvalidRecord);
        }
        tx.exec_drop("UPDATE cn100_characters SET character_name=:name,snapshot_json=:raw WHERE character_id=:id AND account_id=:owner AND slot_value=:slot",
            params!{"name"=>&renamed.name,"raw"=>row_json.to_string(),"id"=>old.id,"owner"=>owner,"slot"=>old.slot}).map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let next = revision.checked_add(1).ok_or(StoreError::Unavailable)?;
        if globals == prior {
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
                params! {"next"=>next,"old"=>revision},
            )
            .map_err(|_| StoreError::Unavailable)?;
        } else {
            tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
                params!{"next"=>next,"old"=>revision,"globals"=>globals.to_string()}).map_err(|_|StoreError::Unavailable)?;
        }
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        roster[index] = renamed;
        Ok(Some(NativeAccountSnapshot {
            revision: next,
            account,
            globals,
            characters: roster,
        }))
    }
}
