//! Generated isolated migration audit cases, no live startup or migration.
use super::*;
use crate::store::stage_migration_audit::{MigrationAudit as Audit, OWNER_SHAPE_SQL};

fn counts(sql: &mut Conn) -> (i64, u64, u64, i64) {
    sql.query_first(
        "SELECT (SELECT revision FROM cn100_world WHERE singleton=1),(SELECT COUNT(*) FROM cn100_accounts),(SELECT COUNT(*) FROM cn100_documents),(SELECT CAST(COALESCE(SUM(revision),0) AS SIGNED) FROM cn100_documents)"
    ).unwrap().unwrap()
}

fn check(reader: &NativeMysqlStore, sql: &mut Conn, expected: Audit) {
    let before = counts(sql);
    assert_eq!(reader.audit_initial_stage_migration(), Ok(expected));
    assert_eq!(counts(sql), before);
}

// Synthetic scalar metadata only. Never insert a malformed account, mutate
// existing data, or transfer any row. Use the exact aggregate predicate.
fn check_owner_shape(sql: &mut Conn) {
    let query = format!(
        "SELECT COALESCE(({OWNER_SHAPE_SQL}),0) FROM (SELECT :owner AS account_id,:meta AS snapshot_json) a"
    );
    for (owner, meta, expected) in [
        ("fixture", r#"{"Id":"fixture"}"#, true),
        ("123", r#"{"Id":123}"#, false),
        ("fixture", r#"{"Id":"other"}"#, false),
        ("fixture", r#"{"Id":null}"#, false),
        ("fixture", r#"{}"#, false),
        ("fixture ", r#"{"Id":"fixture "}"#, false),
        ("fixture\n", r#"{"Id":"fixture\n"}"#, false),
        ("测试", r#"{"Id":"测试"}"#, false),
    ] {
        let result: Option<bool> = sql
            .exec_first(&query, params! {"owner"=>owner,"meta"=>meta})
            .unwrap();
        assert_eq!(result, Some(expected));
    }
}

fn reader(database: &str, user: &str, password: &str, launch: LaunchConfig) -> NativeMysqlStore {
    NativeMysqlStore::open_with_launch_config(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            database,
            user,
            password.to_owned(),
        )
        .unwrap(),
        launch,
    )
    .unwrap()
}

fn realm(sql: &mut Conn) {
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
        params! {"key"=>REALM_KEY,"payload"=>REALM90},
    )
    .unwrap();
    assert_eq!(sql.affected_rows(), 1);
}

// A deliberately invalid reserved key in a newly generated test schema only.
// It is not a gameplay receipt, account grant, migration, repair or deletion.
fn unsupported_fixture(sql: &mut Conn) {
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
        params!{"key"=>"cap/account/v2/operator-negative-fixture","payload"=>r#"{"schema_version":2}"#},
    ).unwrap();
    assert_eq!(sql.affected_rows(), 1);
}

#[test]
#[ignore = "generated isolated local MySQL, read-only migration aggregate; targeted only"]
fn actual_stage_migration_audit_private() {
    let positive = env("CAP_STAGE_MIGRATION_POS_DATABASE");
    let historical = env("CAP_STAGE_MIGRATION_HIST_DATABASE");
    let unmigrated = env("CAP_STAGE_MIGRATION_OLD_DATABASE");
    let user = env("CAP_STAGE_SQL_USER");
    let password = env("CAP_STAGE_SQL_PASSWORD");
    let owner = env("CAP_STAGE_OWNER1");
    let pass = env("CAP_STAGE_PASSWORD1");
    assert!(
        generated_db(&positive, "dnf100_cap_mig_pos_")
            && generated_db(&historical, "dnf100_cap_mig_hist_")
            && generated_db(&unmigrated, "dnf100_cap_mig_old_")
            && positive != historical
            && positive != unmigrated
            && historical != unmigrated
    );
    assert!(hex(&user, "cn100_audit_", 12) && hex(&password, "", 48));
    assert!(hex(&owner, "cap_stage_", 8) && hex(&pass, "", 48));
    let staged = parse_local_launch_config(Some(STAGED90)).unwrap();
    assert!(staged.require_live_startup_ready().is_err());
    let seconds = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    let register = request(&owner, &pass);

    let (fresh, mut fresh_sql) = new_schema(&positive, &user, &password);
    assert_eq!(counts(&mut fresh_sql).1, 0);
    assert_eq!(counts(&mut fresh_sql).2, 0);
    check_owner_shape(&mut fresh_sql);
    realm(&mut fresh_sql);
    let staged_reader = reader(&positive, &user, &password, staged.clone());
    check(&staged_reader, &mut fresh_sql, Audit::InitialStagedClean);
    let auth = AuthService::new(
        Arc::new(IsolatedStageRepository {
            store: fresh,
            config: staged.clone(),
        }),
        Arc::new(PendingLogins::default()),
    );
    assert_eq!(auth.register(&register, seconds).unwrap().status, 200);
    assert_eq!(counts(&mut fresh_sql).1, 1);
    assert_eq!(counts(&mut fresh_sql).2, 2);
    check(&staged_reader, &mut fresh_sql, Audit::InitialStagedClean);
    unsupported_fixture(&mut fresh_sql);
    check(&staged_reader, &mut fresh_sql, Audit::OrphanOrUnsupported);

    let (legacy, mut legacy_sql) = new_schema(&historical, &user, &password);
    let legacy_auth = AuthService::new(legacy.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(
        legacy_auth.register(&register, seconds).unwrap().status,
        200
    );
    assert_eq!(counts(&mut legacy_sql).1, 1);
    assert_eq!(counts(&mut legacy_sql).2, 0);
    check(&legacy, &mut legacy_sql, Audit::HistoricalClean);
    unsupported_fixture(&mut legacy_sql);
    check(&legacy, &mut legacy_sql, Audit::OrphanOrUnsupported);

    let (old, mut old_sql) = new_schema(&unmigrated, &user, &password);
    let old_auth = AuthService::new(old.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(old_auth.register(&register, seconds).unwrap().status, 200);
    assert_eq!(counts(&mut old_sql).1, 1);
    assert_eq!(counts(&mut old_sql).2, 0);
    check(&old, &mut old_sql, Audit::HistoricalClean);
    // Explicit trusted test realm added *after* genuine old registration;
    // never run account initialization against that old account.
    realm(&mut old_sql);
    let old_reader = reader(&unmigrated, &user, &password, staged);
    check(&old_reader, &mut old_sql, Audit::Unmigrated);
    assert!(
        old_reader
            .launch_config()
            .require_live_startup_ready()
            .is_err()
    );

    println!(
        "NATIVE_CAP_STAGE_MIGRATION_AUDIT_PASS actual_normal_register=3 initial_empty_and_current=2 historical_clean=2 unmigrated=1 orphan_or_unsupported=2 owner_shape_negative=7 aggregate_read_only=true no_migration_or_stage_startup=true"
    );
}
