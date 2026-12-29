//! Account and character settings share the world lock, but never change the
//! authenticated actor's row to a request-supplied identity.
use super::{NativeMysqlStore, StoreError};
use crate::character_options::{SettingsEdit, with_edit};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

pub(crate) struct SettingsSaved {
    pub before_revision: i64,
    pub revision: i64,
    pub before: Value,
    pub globals: Value,
}

impl NativeMysqlStore {
    pub(crate) fn save_native_options(
        &self,
        owner: &str,
        role: Option<u16>,
        edit: &SettingsEdit,
    ) -> Result<Option<SettingsSaved>, StoreError> {
        if owner.is_empty() || edit.character_only() && role.is_none() {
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
        let account: Option<String> = tx
            .exec_first(
                "SELECT account_id FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?;
        if account.as_deref() != Some(owner) {
            return Ok(None);
        }
        if let Some(role) = role {
            let row_owner: Option<String> = tx
                .exec_first(
                    "SELECT account_id FROM cn100_characters WHERE character_id=:id",
                    params! {"id"=>role},
                )
                .map_err(|_| StoreError::Unavailable)?;
            if row_owner.as_deref() != Some(owner) {
                return Ok(None);
            }
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        let Some(next) = with_edit(&globals, owner, role, edit)? else {
            return Ok(None);
        };
        crate::legacy_fixed::preserve_globals(&globals, &next)?;
        let new_revision = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
            params! {"next"=>new_revision,"globals"=>next.to_string(),"old"=>revision},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(Some(SettingsSaved {
            before_revision: revision,
            revision: new_revision,
            before: globals,
            globals: next,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRepository, CharacterRecord, NativeMysqlConfig};
    use serde_json::json;

    #[test]
    #[ignore = "requires a fresh isolated MySQL CI database"]
    fn settings_mysql_commit_reopen_and_failure() {
        let database = std::env::var("RUST_SETTINGS_DATABASE").unwrap();
        assert!(
            database.strip_prefix("dnf100_settings_rust_").is_some_and(
                |suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            )
        );
        let config = || {
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
            )
            .unwrap()
        };
        let store = NativeMysqlStore::initialize_empty(config()).unwrap();
        for owner in ["settings-owner", "settings-other"] {
            assert!(store.create_account(owner, "fixture-only", 100).unwrap());
        }
        let mut sql = NativeMysqlStore::connection(&store.config).unwrap();
        for (id, owner, slot) in [
            (1, "settings-owner", 0),
            (2, "settings-owner", 1),
            (3, "settings-other", 0),
        ] {
            let row = CharacterRecord {
                id,
                account_id: owner.to_owned(),
                slot,
                name: format!("Settings{id}"),
                level: 1,
                job: if id == 1 { 10 } else { 0 },
                state_json: "{ \"unknown\" : 1 }".to_owned(),
                favorite_slot: 0,
                other: Default::default(),
            };
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:snapshot)",params!{"id"=>id,"account"=>owner,"slot"=>slot,"name"=>&row.name,"ordinal"=>id,"snapshot"=>serde_json::to_string(&row).unwrap()}).unwrap();
        }
        let physical = |sql: &mut mysql::Conn| -> Vec<(u16, String)> {
            sql.query(
                "SELECT character_id,snapshot_json FROM cn100_characters ORDER BY character_id",
            )
            .unwrap()
        };
        let before = physical(&mut sql);
        let revision = store.world_revision().unwrap();
        let edit = SettingsEdit::Bindings(b"fixture\t10\n".to_vec());
        assert!(
            store
                .save_native_options("settings-owner", Some(3), &edit)
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .save_native_options("settings-missing", Some(1), &edit)
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .save_native_options("settings-owner", None, &edit)
                .unwrap()
                .is_none()
        );
        assert_eq!(store.world_revision().unwrap(), revision);
        assert!(
            store
                .save_native_options("settings-owner", Some(1), &edit)
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .save_native_options("settings-owner", Some(1), &edit)
                .unwrap()
                .is_none()
        );
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        assert_eq!(physical(&mut sql), before);
        let other = store.account_snapshot("settings-other").unwrap();
        assert!(other.globals["NativeOptions"]["settings-other"].is_null());
        let row = store.account_snapshot("settings-owner").unwrap();
        let first = crate::character_options::character_options(&row, &row.characters[0])
            .unwrap()
            .1;
        assert_eq!(first[0], 1);
        assert_eq!(&first[5..], b"fixture\t10\n");
        let second = crate::character_options::character_options(&row, &row.characters[1])
            .unwrap()
            .1;
        assert_eq!(second[0], 0);
        assert_ne!(&second[5..], b"fixture\t10\n");
        let old_globals = store.world_globals().unwrap();
        // This schema is disposable and generated inside the CI runner. The
        // injected write failure must not mutate any physical row/profile.
        sql.query_drop("CREATE TRIGGER reject_settings_save BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI settings save failure'").unwrap();
        assert!(matches!(
            store.save_native_options("settings-owner", Some(2), &edit),
            Err(StoreError::Unavailable)
        ));
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        assert_eq!(store.world_globals().unwrap(), old_globals);
        assert_eq!(physical(&mut sql), before);
        sql.query_drop("DROP TRIGGER reject_settings_save").unwrap();
        let reopened = NativeMysqlStore::open(config()).unwrap();
        assert_eq!(reopened.world_globals().unwrap(), old_globals);
        let account_edit = SettingsEdit::Flag {
            choice: 0,
            enabled: true,
        };
        assert!(
            reopened
                .save_native_options("settings-owner", None, &account_edit)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            reopened.world_globals().unwrap()["NativeOptions"]["settings-owner"]["Flags"],
            json!(0x10001)
        );
        assert_eq!(physical(&mut sql), before);
        let c1_edits = [
            SettingsEdit::SkippedStory(65534),
            SettingsEdit::TrackedQuests(vec![5936, 3145, 4_000_000_000]),
            SettingsEdit::StoryLevel(100),
        ];
        for edit in &c1_edits {
            let revision = reopened.world_revision().unwrap();
            for role in [None, Some(3)] {
                assert!(
                    reopened
                        .save_native_options("settings-owner", role, edit)
                        .unwrap()
                        .is_none()
                );
            }
            assert_eq!(reopened.world_revision().unwrap(), revision);
            assert!(
                reopened
                    .save_native_options("settings-owner", Some(1), edit)
                    .unwrap()
                    .is_some()
            );
            assert!(
                reopened
                    .save_native_options("settings-owner", Some(1), edit)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(reopened.world_revision().unwrap(), revision + 1);
            let saved = reopened.world_globals().unwrap();
            sql.query_drop("CREATE TRIGGER reject_settings_c1_save BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI settings C1 save failure'").unwrap();
            assert!(matches!(
                reopened.save_native_options("settings-owner", Some(2), edit),
                Err(StoreError::Unavailable)
            ));
            assert_eq!(reopened.world_revision().unwrap(), revision + 1);
            assert_eq!(reopened.world_globals().unwrap(), saved);
            assert_eq!(physical(&mut sql), before);
            sql.query_drop("DROP TRIGGER reject_settings_c1_save")
                .unwrap();
        }
        let final_store = NativeMysqlStore::open(config()).unwrap();
        let c1_globals = final_store.world_globals().unwrap();
        let profile = &c1_globals["NativeOptions"]["settings-owner"]["Characters"]["1"];
        assert_eq!(profile["SkippedStories"], json!([65534]));
        assert_eq!(
            profile["TrackedQuests"],
            json!([5936, 3145, 4_000_000_000u32])
        );
        assert_eq!(profile["StoryLevel"], 100);
        assert!(c1_globals["NativeOptions"]["settings-owner"]["Characters"]["2"].is_null());
        println!(
            "NATIVE_SETTINGS_MYSQL_PASS owner-isolation=true persistence=true duplicate=true rollback=true"
        );
        println!(
            "NATIVE_SETTINGS_C1_MYSQL_PASS story=true tracking=true level=true isolation=true duplicate=true rollback=true reopen=true"
        );
    }
}
