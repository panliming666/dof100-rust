//! The order operation permutes only an authenticated account's existing
//! physical slots. Stage all moves and metadata writes under the world CAS.
use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::{
    character_order::{self, OrderRequest},
    selection_session::RequestedRoster,
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl NativeMysqlStore {
    pub(crate) fn change_character_order(
        &self,
        owner: &str,
        expected: &[CharacterRecord],
        authority: &BTreeMap<u16, RequestedRoster>,
        request: &OrderRequest,
    ) -> Result<Option<NativeAccountSnapshot>, StoreError> {
        if owner.is_empty() || expected.iter().any(|row| row.account_id != owner) {
            return Ok(None);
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
            .ok_or(StoreError::InvalidRecord)?;
        let Some(account_raw): Option<String> = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?
        else {
            return Ok(None);
        };
        let account: AccountRecord =
            serde_json::from_str(&account_raw).map_err(|_| StoreError::InvalidRecord)?;
        if account.id != owner || revision < 0 {
            return Err(StoreError::InvalidRecord);
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        let all = roles::read_roles(&mut tx)?;
        let mut roster: Vec<_> = all
            .iter()
            .filter(|row| row.account_id == owner)
            .cloned()
            .collect();
        roster.sort_by_key(|row| row.slot);
        if roster.len() != expected.len() || authority.len() != expected.len() {
            return Ok(None);
        }
        let mut snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters: roster.clone(),
        };
        for (current, old) in roster.iter().zip(expected) {
            if current.id != old.id || current.slot != old.slot {
                return Ok(None);
            }
            let Some(old) = authority.get(&current.id) else {
                return Ok(None);
            };
            let live = RequestedRoster::from_physical(&snapshot, current)?;
            if live.row != old.row || live.fixed_revision != old.fixed_revision {
                return Ok(None);
            }
        }
        let Some(planned) = character_order::plan(owner, &roster, request) else {
            return Ok(None);
        };
        if planned == roster {
            return Ok(Some(snapshot));
        }
        // Snapshot each original row and ordinal before the first write.
        // Source deletes rows that changed physical slots before reinserting,
        // so a swap never hits the unique (account,slot) constraint halfway.
        let mut writes = Vec::new();
        for next in &planned {
            let old = roster
                .iter()
                .find(|r| r.id == next.id)
                .ok_or(StoreError::InvalidRecord)?;
            if old == next {
                continue;
            }
            crate::legacy_fixed::preserve_row(&snapshot.globals, old, next)?;
            let (ordinal,raw):(i32,String)=tx.exec_first("SELECT ordinal_value,snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND slot_value=:slot",params!{"id"=>old.id,"owner"=>owner,"slot"=>old.slot}).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
            let mut row: Value =
                serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
            row["Slot"] = json!(next.slot);
            if next.favorite_slot == 0 {
                row.as_object_mut()
                    .ok_or(StoreError::InvalidRecord)?
                    .remove("FavoriteSlot");
            } else {
                row["FavoriteSlot"] = json!(next.favorite_slot);
            }
            let verify: CharacterRecord =
                serde_json::from_value(row.clone()).map_err(|_| StoreError::InvalidRecord)?;
            if &verify != next {
                return Err(StoreError::InvalidRecord);
            }
            writes.push((old, next, ordinal, raw, row.to_string()));
        }
        for (old, next, _, raw, _) in &writes {
            if old.slot != next.slot {
                tx.exec_drop("DELETE FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND slot_value=:slot AND snapshot_json=:old",params!{"id"=>old.id,"owner"=>owner,"slot"=>old.slot,"old"=>raw}).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        for (old, next, ordinal, raw, saved) in &writes {
            if old.slot != next.slot {
                tx.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:raw)",params!{"id"=>next.id,"owner"=>owner,"slot"=>next.slot,"name"=>&next.name,"ordinal"=>ordinal,"raw"=>saved}).map_err(|_|StoreError::Unavailable)?;
            } else {
                tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:raw WHERE character_id=:id AND account_id=:owner AND slot_value=:slot AND snapshot_json=:old",params!{"id"=>old.id,"owner"=>owner,"slot"=>old.slot,"raw"=>saved,"old"=>raw}).map_err(|_|StoreError::Unavailable)?;
            }
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
        let next_revision = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
            params! {"next"=>next_revision,"old"=>revision},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        snapshot.revision = next_revision;
        snapshot.characters = planned;
        Ok(Some(snapshot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRepository, NativeMysqlConfig};
    #[test]
    #[ignore = "fresh isolated MySQL CI database only"]
    fn role_order_mysql_atomic_and_stale_authority() {
        let db = std::env::var("RUST_ROLE_ORDER_DATABASE").unwrap();
        assert!(
            db.strip_prefix("dnf100_role_order_rust_").is_some_and(
                |suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            )
        );
        let config = || {
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
                std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
            )
            .unwrap()
        };
        let store = NativeMysqlStore::initialize_empty(config()).unwrap();
        for owner in ["owner", "other"] {
            assert!(store.create_account(owner, "fixture", 100).unwrap());
        }
        let mut sql = NativeMysqlStore::connection(&store.config).unwrap();
        for (id, owner, slot, favorite_slot) in [
            (1, "owner", 0, 1),
            (2, "owner", 3, 0),
            (3, "owner", 5, 3),
            (4, "other", 0, 0),
        ] {
            let row = CharacterRecord {
                id,
                account_id: owner.to_owned(),
                slot,
                name: format!("Role{id}"),
                level: 1,
                job: 0,
                state_json: format!("{{ \"cera\" : 0, \"extra\" : {id} }}"),
                favorite_slot,
                other: Default::default(),
            };
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ord,:raw)",params!{"id"=>id,"owner"=>owner,"slot"=>slot,"name"=>&row.name,"ord"=>id,"raw"=>serde_json::to_string(&row).unwrap()}).unwrap();
        }
        let physical = |sql: &mut mysql::Conn| -> Vec<(u16, u16, i32, String)> {
            sql.query("SELECT character_id,slot_value,ordinal_value,snapshot_json FROM cn100_characters ORDER BY character_id").unwrap()
        };
        let initial = store.account_snapshot("owner").unwrap();
        let authority = |snapshot: &NativeAccountSnapshot| {
            snapshot
                .characters
                .iter()
                .map(|row| {
                    (
                        row.id,
                        RequestedRoster::from_physical(snapshot, row).unwrap(),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        };
        let previous = physical(&mut sql);
        let request = OrderRequest {
            swap: true,
            before: false,
            source_fixed: false,
            source: 0,
            target_fixed: false,
            target: 2,
        };
        let baseline = store.world_revision().unwrap();
        assert!(
            store
                .change_character_order(
                    "other",
                    &initial.characters,
                    &authority(&initial),
                    &request
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(physical(&mut sql), previous);
        sql.query_drop("CREATE TRIGGER role_order_reject_move BEFORE INSERT ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI move rollback'").unwrap();
        assert!(matches!(
            store.change_character_order(
                "owner",
                &initial.characters,
                &authority(&initial),
                &request
            ),
            Err(StoreError::Unavailable)
        ));
        assert_eq!(physical(&mut sql), previous);
        assert_eq!(store.world_revision().unwrap(), baseline);
        sql.query_drop("DROP TRIGGER role_order_reject_move")
            .unwrap();
        let changed = store
            .change_character_order("owner", &initial.characters, &authority(&initial), &request)
            .unwrap()
            .unwrap();
        assert_eq!(
            changed
                .characters
                .iter()
                .map(|row| (row.id, row.slot, row.favorite_slot))
                .collect::<Vec<_>>(),
            vec![(3, 0, 1), (2, 3, 0), (1, 5, 3)]
        );
        assert_eq!(store.world_revision().unwrap(), baseline + 1);
        assert!(
            store
                .change_character_order(
                    "owner",
                    &initial.characters,
                    &authority(&initial),
                    &request
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(store.world_revision().unwrap(), baseline + 1);
        let noop = OrderRequest {
            swap: true,
            before: false,
            source_fixed: false,
            source: 1,
            target_fixed: false,
            target: 1,
        };
        assert!(
            store
                .change_character_order("owner", &changed.characters, &authority(&changed), &noop)
                .unwrap()
                .is_some()
        );
        assert_eq!(store.world_revision().unwrap(), baseline + 1);
        // A hidden material revision can change with identical physical rows.
        // A stale roster must not be admitted by comparing IDs/slots alone.
        let mut newer_globals = store.world_globals().unwrap();
        newer_globals["AccountFixedMaterials"]["owner"]["Revision"] = json!(1);
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+1,globals_json=:raw WHERE singleton=1",
            params! {"raw"=>newer_globals.to_string()},
        )
        .unwrap();
        assert!(
            store
                .change_character_order("owner", &changed.characters, &authority(&changed), &noop)
                .unwrap()
                .is_none()
        );
        let fresh = store.account_snapshot("owner").unwrap();
        assert_eq!(fresh.characters, changed.characters);
        assert!(
            store
                .change_character_order("owner", &fresh.characters, &authority(&fresh), &noop)
                .unwrap()
                .is_some()
        );
        assert_eq!(store.world_revision().unwrap(), baseline + 2);
        let reopened = NativeMysqlStore::open(config()).unwrap();
        assert_eq!(reopened.characters("owner").unwrap(), changed.characters);
        assert_eq!(physical(&mut sql)[3], previous[3]);
        for old in &initial.characters {
            let new = changed
                .characters
                .iter()
                .find(|row| row.id == old.id)
                .unwrap();
            assert_eq!(old.state_json, new.state_json);
        }
        println!(
            "NATIVE_CHARACTER_ORDER_MYSQL_PASS atomic=true owner=true stale=true noop=true reopen=true hidden-revision=true"
        );
    }
}
