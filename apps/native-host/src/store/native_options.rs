use super::{AccountRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

impl NativeMysqlStore {
    /// The original NativeOptions records are one account-global save. Recheck
    /// the bound owner (and selected role, if any) under the same world lock.
    /// Invalid or duplicate input never commits a world revision.
    pub(crate) fn save_native_options(
        &self,
        owner: &str,
        selected: Option<u16>,
        op: u16,
        body: &[u8],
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
        let rows = roles::read_roles(&mut tx)?;
        if selected.is_some_and(|id| !rows.iter().any(|r| r.id == id && r.account_id == owner)) {
            return Ok(None);
        }
        let mut globals: Value =
            serde_json::from_str(&raw_globals).map_err(|_| StoreError::InvalidRecord)?;
        let prior = globals.clone();
        let saved = globals.get("NativeOptions").filter(|v| !v.is_null());
        if saved.is_some_and(|map| !map.is_object()) {
            return Err(StoreError::InvalidRecord);
        }
        let Some(updated) = crate::native_options_save::plan(
            saved.and_then(|map| map.get(owner)),
            selected,
            op,
            body,
        )?
        else {
            return Ok(None);
        };
        let map = globals.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        let all_options = map.entry("NativeOptions").or_insert_with(|| json!({}));
        if all_options.is_null() {
            *all_options = json!({});
        }
        all_options
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(owner.to_owned(), updated);
        // The source's generic SaveFile prepares absent baseline account
        // wallets. Only the verified ordinary zero-ledger case is supported
        // here. Never rewrite existing wallet fields or any role StateJson.
        let wallets = map
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        let mut missing = std::collections::BTreeSet::new();
        for row in &rows {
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
        for id in missing {
            wallets.insert(id, json!(0));
        }
        crate::legacy_fixed::preserve_globals(&prior, &globals)?;
        let next = revision.checked_add(1).ok_or(StoreError::Unavailable)?;
        tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
            params!{"next"=>next,"globals"=>globals.to_string(),"old"=>revision}).map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut characters: Vec<_> = rows.into_iter().filter(|r| r.account_id == owner).collect();
        characters.sort_by_key(|row| row.slot);
        Ok(Some(NativeAccountSnapshot {
            revision: next,
            account,
            characters,
            globals,
        }))
    }
}
