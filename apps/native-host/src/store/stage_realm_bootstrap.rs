//! Explicit brand-new realm bootstrapping inside the existing empty-schema
//! metadata transaction. No registration caller, CLI, runtime or migration.
use super::{NativeMysqlStore, StoreError, TxOpts};
use crate::{
    stage_cap_account_view::REALM_KEY,
    stage_launch_config::{
        LaunchConfig,
        continuity::{COMPANION_KEY, expected_new_realm, verify_new_realm_continuity},
    },
};
use mysql::{Transaction, params, prelude::Queryable};

type Record = (String, i64, String);

fn read(tx: &mut Transaction<'_>, key: &str) -> Result<Option<Record>, StoreError> {
    let mut rows: Vec<(String, i64, Option<String>)> = tx.exec(
        "SELECT document_key,revision,CASE WHEN OCTET_LENGTH(payload)<=4096 THEN payload ELSE NULL END FROM cn100_documents WHERE document_key=:key LIMIT 2 FOR UPDATE",
        params! {"key"=>key},
    ).map_err(|_| StoreError::Unavailable)?;
    match rows.len() {
        0 => Ok(None),
        1 => {
            let (stored, revision, raw) = rows.pop().ok_or(StoreError::InvalidRecord)?;
            if stored != key {
                return Err(StoreError::InvalidRecord);
            }
            Ok(Some((
                stored,
                revision,
                raw.ok_or(StoreError::InvalidRecord)?,
            )))
        }
        _ => Err(StoreError::InvalidRecord),
    }
}

fn parts(row: &Option<Record>) -> Option<(&str, i64, &str)> {
    row.as_ref()
        .map(|(key, revision, raw)| (key.as_str(), *revision, raw.as_str()))
}

fn verify_pair(tx: &mut Transaction<'_>, launch: &LaunchConfig) -> Result<(), StoreError> {
    let realm = read(tx, REALM_KEY)?;
    let manifest = read(tx, COMPANION_KEY)?;
    verify_new_realm_continuity(launch, parts(&realm), parts(&manifest))
        .map_err(|_| StoreError::InvalidConfig)
}

/// Only called by the existing empty-schema initializer after creation of
/// metadata in the same uncommitted transaction. No schema migration or seed
/// of account/game state. A failed insert aborts the enclosing transaction.
pub(super) fn insert_new_realm_pair(
    tx: &mut Transaction<'_>,
    launch: &LaunchConfig,
) -> Result<(), StoreError> {
    let (realm, manifest) = expected_new_realm(launch).map_err(|_| StoreError::InvalidConfig)?;
    let world: Option<(i64, String)> = tx
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE")
        .map_err(|_| StoreError::Unavailable)?;
    let schema: Option<i32> = tx
        .query_first("SELECT version FROM cn100_schema WHERE singleton=1 FOR UPDATE")
        .map_err(|_| StoreError::Unavailable)?;
    let counts: Option<(u64,u64,u64)> = tx.query_first(
        "SELECT (SELECT COUNT(*) FROM cn100_accounts),(SELECT COUNT(*) FROM cn100_characters),(SELECT COUNT(*) FROM cn100_documents)",
    ).map_err(|_| StoreError::Unavailable)?;
    if schema != Some(1)
        || world
            .as_ref()
            .map(|(rev, globals)| (*rev, globals.as_str()))
            != Some((0, "{}"))
        || counts != Some((0, 0, 0))
    {
        return Err(StoreError::AlreadyInitialized);
    }
    if read(tx, REALM_KEY)?.is_some() || read(tx, COMPANION_KEY)?.is_some() {
        return Err(StoreError::AlreadyInitialized);
    }
    for (key, value) in [(REALM_KEY, realm), (COMPANION_KEY, manifest)] {
        let payload = serde_json::to_string(&value).map_err(|_| StoreError::InvalidRecord)?;
        tx.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
            params! {"key"=>key,"payload"=>&payload},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
    }
    verify_pair(tx, launch)
}

impl NativeMysqlStore {
    /// Explicit new-realm continuity check, not live startup readiness.
    /// A v1-only old realm or an orphan companion fails this check; no repair.
    pub fn check_staged_realm_manifest_continuity(&self) -> Result<(), StoreError> {
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let world: Option<i64> = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .map_err(|_| StoreError::Unavailable)?;
        if world.is_none_or(|revision| revision < 0) {
            return Err(StoreError::InvalidRecord);
        }
        let result = verify_pair(&mut tx, self.launch_config());
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{stage_launch_config::parse_local_launch_config, store::NativeMysqlConfig};
    use mysql::{Conn, OptsBuilder};

    #[test]
    #[ignore = "one freshly generated isolated empty local MySQL schema only"]
    fn actual_explicit_new_realm_pair_private() {
        fn env(key: &str) -> String {
            std::env::var(key).expect("required generated realm fixture environment")
        }
        fn hex(s: &str, prefix: &str, count: usize) -> bool {
            s.strip_prefix(prefix).is_some_and(|v| {
                v.len() == count && v.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
            })
        }
        let database = env("CAP_STAGE_BOOTSTRAP_DATABASE");
        let user = env("CAP_STAGE_BOOTSTRAP_SQL_USER");
        let password = env("CAP_STAGE_BOOTSTRAP_SQL_PASSWORD");
        assert!(
            database
                .strip_prefix("dnf100_cap_realm_pair_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        assert!(hex(&user, "cn100_audit_", 12) && hex(&password, "", 48));
        let local = || {
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap()
        };
        let config = |release| {
            parse_local_launch_config(Some(format!(
            r#"{{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":{release},"rules":[]}}"#
        ).as_bytes())).unwrap()
        };
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database.as_str()))
                .user(Some(user.as_str()))
                .pass(Some(password.as_str())),
        )
        .unwrap();
        let object_count = |sql: &mut Conn| -> Option<u64> {
            sql.query_first(
            "SELECT (SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()) + (SELECT COUNT(*) FROM information_schema.routines WHERE routine_schema=DATABASE()) + (SELECT COUNT(*) FROM information_schema.events WHERE event_schema=DATABASE())"
        ).unwrap()
        };
        assert_eq!(object_count(&mut sql), Some(0));
        let legacy = parse_local_launch_config(None).unwrap();
        assert!(matches!(
            NativeMysqlStore::initialize_empty_with_staged_realm(local(), legacy),
            Err(StoreError::InvalidConfig)
        ));
        assert_eq!(object_count(&mut sql), Some(0));
        let store =
            NativeMysqlStore::initialize_empty_with_staged_realm(local(), config(86)).unwrap();
        assert!(store.launch_config().require_live_startup_ready().is_err());
        assert_eq!(store.check_staged_realm_manifest_continuity(), Ok(()));
        let read_all = |sql: &mut Conn| -> (i64, String, u64, u64, Vec<Record>) {
            let (rev, globals) = sql
                .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
                .unwrap()
                .unwrap();
            let accounts = sql
                .query_first("SELECT COUNT(*) FROM cn100_accounts")
                .unwrap()
                .unwrap();
            let roles = sql
                .query_first("SELECT COUNT(*) FROM cn100_characters")
                .unwrap()
                .unwrap();
            let docs=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
            (rev, globals, accounts, roles, docs)
        };
        let before = read_all(&mut sql);
        assert!(
            before.0 == 0
                && before.1 == "{}"
                && before.2 == 0
                && before.3 == 0
                && before.4.len() == 2
        );
        assert!(matches!(
            NativeMysqlStore::initialize_empty_with_staged_realm(local(), config(86)),
            Err(StoreError::AlreadyInitialized)
        ));
        let wrong = NativeMysqlStore::open_with_launch_config(local(), config(90)).unwrap();
        assert_eq!(
            wrong.check_staged_realm_manifest_continuity(),
            Err(StoreError::InvalidConfig)
        );
        assert!(read_all(&mut sql) == before);
        // Negative record-shape observations inside *rolled back* transactions
        // on only this disposable schema; no durable partial realm is created.
        for key in [REALM_KEY, COMPANION_KEY] {
            let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
            let world: Option<i64> = tx
                .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
                .unwrap();
            assert_eq!(world, Some(0));
            tx.exec_drop("DELETE FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key",params!{"key"=>key}).unwrap();
            assert_eq!(tx.affected_rows(), 1);
            assert_eq!(
                verify_pair(&mut tx, &config(86)),
                Err(StoreError::InvalidConfig)
            );
            tx.rollback().unwrap();
            assert!(read_all(&mut sql) == before);
        }
        assert_eq!(store.check_staged_realm_manifest_continuity(), Ok(()));
        println!(
            "NATIVE_CAP_STAGE_REALM_PAIR_PASS actual_new_empty_schema=1 exact_pair_revision1=2 duplicate_init_refused=1 historical_preflight_zero=1 wrong_release_refused=1 partial_pair_rollback=2 physical_unchanged=true no_game_or_stage_activation=true"
        );
    }
}
