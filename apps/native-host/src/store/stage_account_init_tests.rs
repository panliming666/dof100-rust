//! Private actual isolated test for the ordinary account registration path.
//! The test adapter changes no auth behavior and cannot be registered live.
//! The only seeded row is the explicit operator realm setting in a new,
//! generated dedicated schema; accounts are all created by AuthService.
use super::*;
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    stage_cap_account_view::{REALM_KEY, account_key},
    stage_launch_config::{LaunchConfig, parse_local_launch_config},
};
use std::sync::Arc;

const STAGED90:&[u8]=br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":90,"rules":[]}"#;
const STAGED86:&[u8]=br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":86,"rules":[]}"#;
const REALM90: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":90}"#;

// The existing standard AuthService owns all request parsing, password
// hashing and duplicate handling. This private fixture merely selects the
// reviewed in-transaction stage plan for the existing repository method.
struct IsolatedStageRepository {
    store: Arc<NativeMysqlStore>,
    config: LaunchConfig,
}
impl AccountRepository for IsolatedStageRepository {
    fn account(&self, account: &str) -> Result<Option<AccountRecord>, StoreError> {
        self.store.account(account)
    }
    fn create_account(
        &self,
        account: &str,
        hash: &str,
        now_seconds: i64,
    ) -> Result<bool, StoreError> {
        self.store
            .create_account_inner(account, hash, now_seconds, Some(&self.config))
    }
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("required isolated CAP fixture environment"))
}
fn hex(value: &str, prefix: &str, count: usize) -> bool {
    value
        .strip_prefix(prefix)
        .is_some_and(|v| v.len() == count && v.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
}
fn generated_db(value: &str, prefix: &str) -> bool {
    value
        .strip_prefix(prefix)
        .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Clone, PartialEq, Eq)]
struct Physical {
    revision: i64,
    globals: String,
    // Account metadata only. Never transport raw account snapshot/credentials.
    accounts: Vec<(String, i32, String, i64)>,
    role_count: u64,
    documents: Vec<(String, i64, String)>,
}
fn capture(sql: &mut Conn) -> Physical {
    let (revision, globals) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let accounts=sql.query("SELECT account_id,ordinal_value,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Created')) AS SIGNED) FROM cn100_accounts ORDER BY ordinal_value,account_id").unwrap();
    let role_count = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .unwrap()
        .unwrap();
    let documents = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Physical {
        revision,
        globals,
        accounts,
        role_count,
        documents,
    }
}
fn new_schema(database: &str, user: &str, password: &str) -> (Arc<NativeMysqlStore>, Conn) {
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        database,
        user,
        password.to_owned(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    (store, sql)
}
fn initial_payload(owner: &str) -> Value {
    let empty = json!({"fame":null,"recovery":null,"rounds":[],"final_since":null,"accepted":null,"final_round":null});
    json!({"schema_version":1,"rule_version":1,"owner_id":owner,"chain86":empty.clone(),"chain90":empty})
}
fn exact_document(p: &Physical, owner: &str) {
    let key = account_key(owner).unwrap();
    let (stored_key, revision, payload) = p.documents.iter().find(|(k, _, _)| k == &key).unwrap();
    assert!(stored_key == &key && *revision == 1);
    assert!(serde_json::from_str::<Value>(payload).unwrap() == initial_payload(owner));
}
fn request(owner: &str, password: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({"account":owner,"password":password})).unwrap()
}

#[test]
#[ignore = "generated isolated local MySQL, existing normal AuthService registration; targeted only"]
fn actual_stage_new_account_initial86_private() {
    let staged_db = env("CAP_STAGE_ACCOUNT_DATABASE");
    let historical_db = env("CAP_STAGE_HISTORICAL_DATABASE");
    let user = env("CAP_STAGE_SQL_USER");
    let sql_password = env("CAP_STAGE_SQL_PASSWORD");
    let owner1 = env("CAP_STAGE_OWNER1");
    let owner2 = env("CAP_STAGE_OWNER2");
    let owner3 = env("CAP_STAGE_OWNER3");
    let pass1 = env("CAP_STAGE_PASSWORD1");
    let pass2 = env("CAP_STAGE_PASSWORD2");
    let pass3 = env("CAP_STAGE_PASSWORD3");
    let mac = env("CAP_STAGE_MAC");
    assert!(
        generated_db(&staged_db, "dnf100_cap_stage_")
            && generated_db(&historical_db, "dnf100_cap_historic_")
            && staged_db != historical_db
    );
    assert!(hex(&user, "cn100_audit_", 12) && hex(&sql_password, "", 48) && hex(&mac, "", 12));
    assert!(
        hex(&owner1, "cap_stage_", 8)
            && hex(&owner2, "cap_stage_", 8)
            && hex(&owner3, "cap_stage_", 8)
            && owner1 != owner2
            && owner1 != owner3
            && owner2 != owner3
    );
    assert!(
        hex(&pass1, "", 48)
            && hex(&pass2, "", 48)
            && hex(&pass3, "", 48)
            && pass1 != pass2
            && pass1 != pass3
            && pass2 != pass3
    );
    let config90 = parse_local_launch_config(Some(STAGED90)).unwrap();
    let config86 = parse_local_launch_config(Some(STAGED86)).unwrap();
    let (store, mut sql) = new_schema(&staged_db, &user, &sql_password);
    let empty = capture(&mut sql);
    assert!(empty.accounts.is_empty() && empty.role_count == 0 && empty.documents.is_empty());
    assert_eq!(store.check_launch_realm_consistency(), Ok(()));
    assert!(capture(&mut sql) == empty);
    // Trusted operator configuration only, in this known new isolated schema;
    // no account, role, gameplay fact, stage or asset is seeded.
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
        params! {"key"=>REALM_KEY,"payload"=>REALM90},
    )
    .unwrap();
    assert_eq!(sql.affected_rows(), 1);
    let start = capture(&mut sql);
    assert!(
        start.accounts.is_empty()
            && start.role_count == 0
            && start.revision == empty.revision
            && start.globals == empty.globals
            && start.documents == [(REALM_KEY.to_owned(), 1, REALM90.to_owned())]
    );

    // Independent read-only startup consistency checks on this generated
    // selected schema. The original historical store cannot silently start
    // against a persisted staged realm.
    assert_eq!(
        store.check_launch_realm_consistency(),
        Err(StoreError::InvalidConfig)
    );
    for (launch, expected) in [
        (config90.clone(), Ok(())),
        (config86.clone(), Err(StoreError::InvalidConfig)),
    ] {
        let database_config = NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &staged_db,
            &user,
            sql_password.clone(),
        )
        .unwrap();
        let stage_reader =
            NativeMysqlStore::open_with_launch_config(database_config, launch).unwrap();
        assert_eq!(stage_reader.check_launch_realm_consistency(), expected);
        assert!(
            stage_reader
                .launch_config()
                .require_live_startup_ready()
                .is_err()
        );
    }
    assert!(capture(&mut sql) == start);
    let auth = AuthService::new(
        Arc::new(IsolatedStageRepository {
            store: store.clone(),
            config: config90,
        }),
        Arc::new(PendingLogins::default()),
    );
    let now = SystemHostClock.unix_millis().unwrap();
    let seconds = (now / 1000) as i64;
    let first = request(&owner1, &pass1);
    assert_eq!(auth.register(&first, seconds).unwrap().status, 200);
    let one = capture(&mut sql);
    assert!(
        one.revision == start.revision + 1
            && one.accounts.len() == 1
            && one.role_count == 0
            && one.documents.len() == 2
    );
    assert!(
        one.accounts[0].0 == owner1 && one.accounts[0].2 == owner1 && one.accounts[0].3 == seconds
    );
    assert!(
        one.documents
            .contains(&(REALM_KEY.to_owned(), 1, REALM90.to_owned()))
    );
    exact_document(&one, &owner1);

    // Existing normal duplicate request is rejected, even with another
    // generated password; original verified login still succeeds.
    assert_eq!(
        auth.register(&request(&owner1, &pass2), seconds)
            .unwrap()
            .status,
        409
    );
    assert!(capture(&mut sql) == one);
    let correct =
        serde_json::to_vec(&json!({"account":owner1,"password":pass1,"mac":mac})).unwrap();
    let wrong = serde_json::to_vec(&json!({"account":owner1,"password":pass2,"mac":mac})).unwrap();
    assert_eq!(
        auth.login(&wrong, SystemHostClock.unix_millis().unwrap())
            .unwrap()
            .status,
        401
    );
    assert_eq!(
        auth.login(&correct, SystemHostClock.unix_millis().unwrap())
            .unwrap()
            .status,
        200
    );
    assert!(capture(&mut sql) == one);

    assert_eq!(
        auth.register(&request(&owner2, &pass2), seconds)
            .unwrap()
            .status,
        200
    );
    let two = capture(&mut sql);
    assert!(
        two.revision == one.revision + 1
            && two.accounts.len() == 2
            && two.role_count == 0
            && two.documents.len() == 3
    );
    assert!(
        two.accounts[0] == one.accounts[0]
            && two.accounts[1].0 == owner2
            && two.accounts[1].2 == owner2
            && two.accounts[1].3 == seconds
    );
    assert!(one.documents.iter().all(|d| two.documents.contains(d)));
    exact_document(&two, &owner1);
    exact_document(&two, &owner2);
    assert!(account_key(&owner1) != account_key(&owner2));

    // Requesting release86 against the actual explicit realm90 fails before
    // account mutation; no fallback to legacy or arbitrary migration.
    let mismatch = AuthService::new(
        Arc::new(IsolatedStageRepository {
            store: store.clone(),
            config: config86,
        }),
        Arc::new(PendingLogins::default()),
    );
    assert!(matches!(
        mismatch.register(&request(&owner3, &pass3), seconds),
        Err(StoreError::InvalidRecord)
    ));
    assert!(capture(&mut sql) == two);
    assert!(store.account(&owner3).unwrap().is_none());

    // Independent generated historical schema: unchanged normal repository.
    // The same generated first owner is registered normally for a whole
    // world/meta comparison; no realm or stage doc is inserted at all.
    let (historical, mut historical_sql) = new_schema(&historical_db, &user, &sql_password);
    let historical_before = capture(&mut historical_sql);
    assert!(
        historical_before.accounts.is_empty()
            && historical_before.role_count == 0
            && historical_before.documents.is_empty()
            && historical_before.revision == empty.revision
            && historical_before.globals == empty.globals
    );
    let old_auth = AuthService::new(historical, Arc::new(PendingLogins::default()));
    assert_eq!(old_auth.register(&first, seconds).unwrap().status, 200);
    let old = capture(&mut historical_sql);
    assert!(
        old.revision == historical_before.revision + 1
            && old.revision == one.revision
            && old.accounts == one.accounts
            && old.role_count == 0
            && old.documents.is_empty()
            && serde_json::from_str::<Value>(&old.globals).unwrap()
                == serde_json::from_str::<Value>(&one.globals).unwrap()
    );
    assert_eq!(
        old_auth
            .register(&request(&owner1, &pass2), seconds)
            .unwrap()
            .status,
        409
    );
    assert!(capture(&mut historical_sql) == old);
    println!(
        "NATIVE_CAP_STAGE_FRESH_ACCOUNT_PASS actual_register=3 staged_own_empty86=2 exact_doc_rev1=2 separate_owners=1 duplicate_zero=2 original_login=1 mismatched_realm_zero=1 historical_unchanged=1 no_role_or_gameplay_grant=true"
    );
}

// Actual stage initializer and ordinary fresh role creation only.
// The normal game startup readiness guard remains in force: no listener,
// game session, C4 token, current owner witness, tutorial, or stage gate.
#[test]
#[ignore = "generated isolated private DB, stage account + existing ordinary role creation only"]
fn actual_stage_initial86_fresh_role_private() {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let positive_db = env("CAP_STAGE_ROLE_POS_DATABASE");
    let absent_db = env("CAP_STAGE_ROLE_ABSENT_DATABASE");
    let user = env("CAP_STAGE_SQL_USER");
    let sql_password = env("CAP_STAGE_SQL_PASSWORD");
    let owner1 = env("CAP_STAGE_OWNER1");
    let owner2 = env("CAP_STAGE_OWNER2");
    let pass1 = env("CAP_STAGE_PASSWORD1");
    let pass2 = env("CAP_STAGE_PASSWORD2");
    let mac = env("CAP_STAGE_MAC");
    assert!(
        generated_db(&positive_db, "dnf100_cap_role_pos_")
            && generated_db(&absent_db, "dnf100_cap_role_absent_")
            && positive_db != absent_db
    );
    assert!(hex(&user, "cn100_audit_", 12) && hex(&sql_password, "", 48) && hex(&mac, "", 12));
    assert!(
        hex(&owner1, "cap_stage_", 8)
            && hex(&owner2, "cap_stage_", 8)
            && owner1 != owner2
            && hex(&pass1, "", 48)
            && hex(&pass2, "", 48)
            && pass1 != pass2
    );
    const REALM86: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":86}"#;
    const HAS_MAP3: &[u8]=br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":86,"rules":[{"key":{"kind":"ordinary_base","dungeon":3},"required_stage":86}]}"#;
    for (database, owner, password, raw_config, role_text) in [
        (&positive_db, &owner1, &pass1, HAS_MAP3, "初档见证甲"),
        (&absent_db, &owner2, &pass2, STAGED86, "初档见证乙"),
    ] {
        let config = parse_local_launch_config(Some(raw_config)).unwrap();
        assert!(
            config.require_live_startup_ready().is_err(),
            "explicit staged runtime remains closed"
        );
        let (store, mut sql) = new_schema(database, &user, &sql_password);
        let empty = capture(&mut sql);
        assert!(empty.accounts.is_empty() && empty.role_count == 0 && empty.documents.is_empty());
        assert_eq!(store.check_launch_realm_consistency(), Ok(()));
        assert!(capture(&mut sql) == empty);
        // Same approved test-only realm creation convention as #796, no
        // account/role/stage state seeded. The normal registration creates
        // its own stage document atomically using the existing store method.
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
            params! {"key"=>REALM_KEY,"payload"=>REALM86},
        )
        .unwrap();
        assert_eq!(sql.affected_rows(), 1);
        let start = capture(&mut sql);
        assert!(
            start.revision == empty.revision
                && start.globals == empty.globals
                && start.accounts.is_empty()
                && start.role_count == 0
                && start.documents == [(REALM_KEY.to_owned(), 1, REALM86.to_owned())]
        );
        // Read-only consistency fence on this same generated schema. Neither
        // exact matching configuration nor an initial account permits live startup.
        assert_eq!(
            store.check_launch_realm_consistency(),
            Err(StoreError::InvalidConfig)
        );
        let mismatched = parse_local_launch_config(Some(STAGED90)).unwrap();
        for (policy, expected) in [
            (config.clone(), Ok(())),
            (mismatched, Err(StoreError::InvalidConfig)),
        ] {
            let mysql_config = NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                database,
                &user,
                sql_password.clone(),
            )
            .unwrap();
            let reader = NativeMysqlStore::open_with_launch_config(mysql_config, policy).unwrap();
            assert_eq!(reader.check_launch_realm_consistency(), expected);
            assert!(reader.launch_config().require_live_startup_ready().is_err());
        }
        assert!(capture(&mut sql) == start);
        let auth = AuthService::new(
            Arc::new(IsolatedStageRepository {
                store: store.clone(),
                config,
            }),
            Arc::new(PendingLogins::default()),
        );
        let seconds = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
        let register = request(owner, password);
        assert_eq!(auth.register(&register, seconds).unwrap().status, 200);
        let registered = capture(&mut sql);
        assert!(
            registered.revision == start.revision + 1
                && registered.accounts.len() == 1
                && registered.role_count == 0
                && registered.documents.len() == 2
        );
        exact_document(&registered, owner);
        let login =
            serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
        assert_eq!(
            auth.login(&login, SystemHostClock.unix_millis().unwrap())
                .unwrap()
                .status,
            200
        );
        assert!(capture(&mut sql) == registered);
        let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
        let name = NativeEncodedRoleName::from_decoded(profile, role_text).unwrap();
        assert_eq!(name.raw().len(), 10);
        // Exact existing ordinary production create_character invocation
        // from #740; no generated gameplay/quest/level beyond original Lv1.
        let created = store
            .create_character(owner, &name, 2, 1, 50, seconds)
            .unwrap()
            .unwrap();
        assert!(
            created.account_id == *owner
                && created.level == 1
                && created.job == 2
                && created.slot == 0
                && created.effective_experience().unwrap() == 0
                && created.state().unwrap()["grow_type"] == 1
        );
        assert_ne!(created.state().unwrap()["tutorial_finished"], true);
        let after = capture(&mut sql);
        assert!(
            after.revision == registered.revision + 1
                && after.accounts == registered.accounts
                && after.role_count == 1
                && after.documents == registered.documents
        );
        exact_document(&after, owner);
        let raw: String=sql.exec_first("SELECT snapshot_json FROM cn100_characters WHERE account_id=:owner AND character_id=:id",params!{"owner"=>owner,"id"=>created.id}).unwrap().unwrap();
        let stored: CharacterRecord = serde_json::from_str(&raw).unwrap();
        assert!(
            stored.account_id == created.account_id
                && stored.id == created.id
                && stored.slot == 0
                && stored.level == 1
                && stored.state().unwrap() == created.state().unwrap()
        );
        assert!(capture(&mut sql) == after);
    }
    println!(
        "NATIVE_CAP_STAGE_FRESH_ROLE_PRIVATE_PASS actual_register=2 actual_login=2 actual_ordinary_lv1=2 initial86_doc_unchanged=2 disjoint_schema=1 no_game_start_or_c4_or_entry=true realm_read_checks=8 realm_zero_write=true"
    );
}

/* Account-level persistence only: two actual ordinary roles under one generated
 * account and one under a different generated account in the same new schema.
 * No gameplay startup, selection, stage display, or content permission. */
#[test]
#[ignore = "generated isolated private DB; existing registration/ordinary role creation only"]
fn actual_stage_initial86_shared_account_roles_private() {
    shared_account_roles_fixture(false, false, false, false);
}

#[test]
#[ignore = "generated isolated private DB; stored-role offline codec only, without game selection"]
fn actual_stage_initial86_stored_roles_codec_private() {
    shared_account_roles_fixture(true, false, false, false);
}

#[test]
#[ignore = "generated isolated private DB; transaction-local stored stage audit only"]
fn actual_stage_initial86_locked_record_audit_private() {
    shared_account_roles_fixture(false, true, false, false);
}

#[test]
#[ignore = "generated isolated new staged realm; transaction-bound restrictive cap only"]
fn actual_stage_initial86_locked_cap_restriction_private() {
    shared_account_roles_fixture(false, false, true, false);
}

#[test]
#[ignore = "generated isolated new release90 realm; verified initial86 restrictive cap only"]
fn actual_stage_initial86_under_release90_locked_cap_private() {
    shared_account_roles_fixture(false, false, true, true);
}

fn shared_account_roles_fixture(
    observe_codec: bool,
    audit_locked: bool,
    ceiling: bool,
    release90: bool,
) {
    assert!(!release90 || ceiling);
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };

    let database = env("CAP_STAGE_SHARED_DATABASE");
    let user = env("CAP_STAGE_SHARED_SQL_USER");
    let sql_password = env("CAP_STAGE_SHARED_SQL_PASSWORD");
    let owner1 = env("CAP_STAGE_SHARED_OWNER1");
    let owner2 = env("CAP_STAGE_SHARED_OWNER2");
    let pass1 = env("CAP_STAGE_SHARED_PASSWORD1");
    let pass2 = env("CAP_STAGE_SHARED_PASSWORD2");
    let mac = env("CAP_STAGE_SHARED_MAC");
    assert!(generated_db(&database, "dnf100_cap_role_shared_"));
    assert!(hex(&user, "cn100_audit_", 12) && hex(&sql_password, "", 48) && hex(&mac, "", 12));
    assert!(
        hex(&owner1, "cap_stage_", 8)
            && hex(&owner2, "cap_stage_", 8)
            && owner1 != owner2
            && hex(&pass1, "", 48)
            && hex(&pass2, "", 48)
            && pass1 != pass2
    );
    const REALM86: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":86}"#;
    let config =
        parse_local_launch_config(Some(if release90 { STAGED90 } else { STAGED86 })).unwrap();
    assert!(config.require_live_startup_ready().is_err());
    let audit_config = config.clone();
    let (store, mut sql, start) = if ceiling {
        let local = NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            sql_password.clone(),
        )
        .unwrap();
        let store = Arc::new(
            NativeMysqlStore::initialize_empty_with_staged_realm(local, config.clone()).unwrap(),
        );
        assert_eq!(store.check_staged_realm_manifest_continuity(), Ok(()));
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database.as_str()))
                .user(Some(user.as_str()))
                .pass(Some(sql_password.as_str())),
        )
        .unwrap();
        let start = capture(&mut sql);
        assert!(
            start.revision == 0
                && start.globals == "{}"
                && start.accounts.is_empty()
                && start.role_count == 0
                && start.documents.len() == 2
        );
        if release90 {
            assert!(
                start
                    .documents
                    .contains(&(REALM_KEY.to_owned(), 1, REALM90.to_owned()))
            );
        }
        (store, sql, start)
    } else {
        let (store, mut sql) = new_schema(&database, &user, &sql_password);
        let empty = capture(&mut sql);
        assert!(empty.accounts.is_empty() && empty.role_count == 0 && empty.documents.is_empty());

        // Identical reviewed test-only initial realm convention as #796/#798.
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
            params! {"key"=>REALM_KEY,"payload"=>REALM86},
        )
        .unwrap();
        assert_eq!(sql.affected_rows(), 1);
        let start = capture(&mut sql);
        assert!(
            start.revision == empty.revision
                && start.globals == empty.globals
                && start.accounts.is_empty()
                && start.role_count == 0
                && start.documents == [(REALM_KEY.to_owned(), 1, REALM86.to_owned())]
        );

        (store, sql, start)
    };

    fn exact_roles(sql: &mut Conn) -> Vec<CharacterRecord> {
        let raw: Vec<(u16, String, u16, String, String)> = sql
            .query("SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        raw.into_iter()
            .map(|(id, owner, slot, name, payload)| {
                let stored: CharacterRecord = serde_json::from_str(&payload).unwrap();
                assert!(
                    stored.id == id
                        && stored.account_id == owner
                        && stored.slot == slot
                        && stored.name == name
                );
                stored
            })
            .collect()
    }

    let auth = AuthService::new(
        Arc::new(IsolatedStageRepository {
            store: store.clone(),
            config,
        }),
        Arc::new(PendingLogins::default()),
    );
    let seconds = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    assert_eq!(
        auth.register(&request(&owner1, &pass1), seconds)
            .unwrap()
            .status,
        200
    );
    let registered1 = capture(&mut sql);
    exact_document(&registered1, &owner1);
    assert!(
        registered1.revision == start.revision + 1
            && registered1.role_count == 0
            && registered1.accounts.len() == 1
            && registered1.documents.len() == start.documents.len() + 1
    );
    assert_eq!(
        auth.register(&request(&owner2, &pass2), seconds)
            .unwrap()
            .status,
        200
    );
    let registered = capture(&mut sql);
    assert!(
        registered.revision == registered1.revision + 1
            && registered.accounts.len() == 2
            && registered.role_count == 0
            && registered.documents.len() == start.documents.len() + 2
            && registered1
                .documents
                .iter()
                .all(|d| registered.documents.contains(d))
    );
    exact_document(&registered, &owner1);
    exact_document(&registered, &owner2);
    assert!(account_key(&owner1).unwrap() != account_key(&owner2).unwrap());

    for (owner, password) in [(&owner1, &pass1), (&owner2, &pass2)] {
        let login =
            serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
        assert_eq!(
            auth.login(&login, SystemHostClock.unix_millis().unwrap())
                .unwrap()
                .status,
            200
        );
        assert!(capture(&mut sql) == registered);
    }

    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut expected_roles: Vec<CharacterRecord> = Vec::new();
    let mut prior = registered.clone();
    for (owner, role_text, slot) in [
        (&owner1, "初档同主甲", 0),
        (&owner1, "初档同主乙", 1),
        (&owner2, "初档异主丙", 0),
    ] {
        let name = NativeEncodedRoleName::from_decoded(profile, role_text).unwrap();
        assert_eq!(name.raw().len(), 10);
        let created = store
            .create_character(owner, &name, 2, 1, 50, seconds)
            .unwrap()
            .unwrap();
        assert!(
            created.account_id == *owner
                && created.level == 1
                && created.job == 2
                && created.slot == slot
                && created.effective_experience().unwrap() == 0
        );
        let state = created.state().unwrap();
        assert!(state["grow_type"] == 1 && state["tutorial_finished"] == false);
        assert!(!expected_roles.iter().any(|r| r.id == created.id));

        // Only the existing normal role creation may add its row and update
        // NextCharId / initialize a missing ordinary zero wallet from prior roles.
        let mut expected_globals: Value = serde_json::from_str(&prior.globals).unwrap();
        let map = expected_globals.as_object_mut().unwrap();
        map.insert("NextCharId".into(), json!(i64::from(created.id) + 1));
        let wallets = map
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .unwrap();
        for existing in &expected_roles {
            wallets
                .entry(existing.account_id.clone())
                .or_insert(json!(0));
            assert_eq!(existing.state().unwrap()["cera"], 0);
        }

        expected_roles.push(created);
        let after = capture(&mut sql);
        assert!(
            after.revision == prior.revision + 1
                && serde_json::from_str::<Value>(&after.globals).unwrap() == expected_globals
                && after.accounts == registered.accounts
                && after.role_count == expected_roles.len() as u64
                && after.documents == registered.documents
                && exact_roles(&mut sql) == expected_roles
        );
        exact_document(&after, &owner1);
        exact_document(&after, &owner2);
        prior = after;
    }

    let own = store.characters(&owner1).unwrap();
    let other = store.characters(&owner2).unwrap();
    assert!(own.as_slice() == &expected_roles[..2] && other.as_slice() == &expected_roles[2..]);
    assert!(own[0].id != own[1].id && own[0].slot == 0 && own[1].slot == 1 && other[0].slot == 0);
    let first_key = account_key(&own[0].account_id).unwrap();
    let second_key = account_key(&own[1].account_id).unwrap();
    let foreign_key = account_key(&other[0].account_id).unwrap();
    assert!(first_key == second_key && first_key != foreign_key);
    // Compare the actual unique account-level stored document for each
    // generated role's account label. This asserts storage, not selection.
    for role in own.iter().chain(other.iter()) {
        exact_document(&prior, &role.account_id);
    }
    assert!(capture(&mut sql) == prior && exact_roles(&mut sql) == expected_roles);
    if ceiling {
        use stage_initial_role_audit::restrict_initial86;
        if release90 {
            assert!(store.launch_config().require_live_startup_ready().is_err());
            assert_eq!(store.check_staged_realm_manifest_continuity(), Ok(()));
            assert!(
                prior
                    .documents
                    .contains(&(REALM_KEY.to_owned(), 1, REALM90.to_owned()))
            );
            assert!(start.documents.iter().all(|d| prior.documents.contains(d)));
        }
        let before = capture(&mut sql);
        let indexed = exact_roles(&mut sql);
        let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
        for role in &indexed {
            let restriction = restrict_initial86(
                &mut tx,
                &audit_config,
                before.revision,
                &role.account_id,
                role,
            )
            .unwrap();
            assert_eq!(restriction.max_level(), 86);
        }
        assert!(matches!(
            restrict_initial86(
                &mut tx,
                &audit_config,
                before.revision,
                &owner1,
                &indexed[2]
            ),
            Err(StoreError::RevisionConflict)
        ));
        assert!(matches!(
            restrict_initial86(
                &mut tx,
                &audit_config,
                before.revision - 1,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::RevisionConflict)
        ));
        for bad in [
            parse_local_launch_config(Some(if release90 { STAGED86 } else { STAGED90 })).unwrap(),
            parse_local_launch_config(None).unwrap(),
        ] {
            assert!(
                restrict_initial86(&mut tx, &bad, before.revision, &owner1, &indexed[0]).is_err()
            );
        }
        tx.rollback().unwrap();
        assert!(capture(&mut sql) == before && exact_roles(&mut sql) == indexed);
        // Test-only negative record observations in rolled-back transactions on
        // the generated fixture, never persist a missing/progressed state.
        let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
        let world: Option<i64> = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .unwrap();
        assert_eq!(world, Some(before.revision));
        tx.exec_drop("DELETE FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key",params!{"key"=>crate::stage_launch_config::continuity::COMPANION_KEY}).unwrap();
        assert_eq!(tx.affected_rows(), 1);
        assert!(matches!(
            restrict_initial86(
                &mut tx,
                &audit_config,
                before.revision,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::InvalidConfig)
        ));
        tx.rollback().unwrap();
        assert!(capture(&mut sql) == before && exact_roles(&mut sql) == indexed);
        let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
        let world: Option<i64> = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .unwrap();
        assert_eq!(world, Some(before.revision));
        tx.exec_drop("UPDATE cn100_documents SET revision=2 WHERE document_key=:key AND revision=1 AND BINARY document_key=BINARY :key",params!{"key"=>&first_key}).unwrap();
        assert_eq!(tx.affected_rows(), 1);
        assert!(matches!(
            restrict_initial86(
                &mut tx,
                &audit_config,
                before.revision,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::InvalidRecord)
        ));
        tx.rollback().unwrap();
        assert!(capture(&mut sql) == before && exact_roles(&mut sql) == indexed);
        if release90 {
            println!(
                "NATIVE_CAP_STAGE_RELEASE90_INITIAL86_PASS actual_new_release90_realm_pair=1 actual_stored_roles=3 initial86_restriction=3 wrong_owner_rejected=1 stale_world_rejected=1 wrong_release_rejected=1 historical_reinterpretation_rejected=1 missing_companion_rollback=1 unsupported_revision_rollback=1 whole_physical_zero_write=true no_game_selection_or_xp=true"
            );
        } else {
            println!(
                "NATIVE_CAP_STAGE_INITIAL86_CEILING_PASS actual_new_realm_pair=1 actual_stored_roles=3 initial86_restriction=3 wrong_owner_rejected=1 stale_world_rejected=1 wrong_release_rejected=1 historical_reinterpretation_rejected=1 missing_companion_rollback=1 unsupported_revision_rollback=1 whole_physical_zero_write=true no_game_selection_or_xp=true"
            );
        }
    }
    if audit_locked {
        use stage_initial_role_audit::audit_initial_stage_record;
        let observed = capture(&mut sql);
        let indexed = exact_roles(&mut sql);
        assert!(observed == prior && indexed == expected_roles);
        // One generated isolated transaction, only bounded exact reads under
        // world/role locks. This is a stored-state integrity check, not a
        // selected or current session witness.
        let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
        for row in &indexed {
            assert_eq!(
                audit_initial_stage_record(
                    &mut tx,
                    &audit_config,
                    observed.revision,
                    &row.account_id,
                    row
                ),
                Ok(())
            );
        }
        assert_eq!(
            audit_initial_stage_record(
                &mut tx,
                &audit_config,
                observed.revision,
                &owner1,
                &indexed[2]
            ),
            Err(StoreError::RevisionConflict)
        );
        assert_eq!(
            audit_initial_stage_record(
                &mut tx,
                &audit_config,
                observed.revision - 1,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::RevisionConflict)
        );
        let wrong_release = parse_local_launch_config(Some(STAGED90)).unwrap();
        let historical = parse_local_launch_config(None).unwrap();
        assert_eq!(
            audit_initial_stage_record(
                &mut tx,
                &wrong_release,
                observed.revision,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::InvalidRecord)
        );
        assert_eq!(
            audit_initial_stage_record(
                &mut tx,
                &historical,
                observed.revision,
                &owner1,
                &indexed[0]
            ),
            Err(StoreError::InvalidRecord)
        );
        tx.rollback().unwrap();
        assert!(capture(&mut sql) == observed && exact_roles(&mut sql) == indexed);
        println!(
            "NATIVE_CAP_STAGE_LOCKED_RECORD_AUDIT_PASS actual_stored_roles=3 same_owner_initial_doc_verified=2 foreign_owner_initial_doc_verified=1 wrong_owner_rejected=1 stale_world_rejected=1 wrong_release_rejected=1 legacy_reinterpretation_rejected=1 whole_physical_zero_write=true no_game_selection_or_xp=true"
        );
    } else if observe_codec {
        use crate::stage_cap_account_view::{View, ViewError, decode_display};
        use dof100_domain::content_stage::ContentStage;
        use dof100_domain::stage_cap_progression::StagePhase;
        // The public codec is pure observation, NOT a game/current-owner
        // witness. Read only these actually stored generated role records /
        // account documents. No game session or selection is constructed.
        let observed = capture(&mut sql);
        let rows = exact_roles(&mut sql);
        assert!(observed == prior && rows == expected_roles);
        fn doc<'a>(p: &'a Physical, key: &str) -> (&'a str, i64, &'a str) {
            let (key, rev, payload) = p.documents.iter().find(|(k, _, _)| k == key).unwrap();
            (key.as_str(), *rev, payload.as_str())
        }
        let realm = doc(&observed, REALM_KEY);
        let first = doc(&observed, &first_key);
        let foreign = doc(&observed, &foreign_key);
        let view_for = |row: &CharacterRecord, document| {
            // These matching labels come only from indexed generated rows;
            // the argument names of the codec do not imply actual selection.
            decode_display(
                &row.account_id,
                row.id,
                &row.account_id,
                Some(realm),
                Some(document),
            )
        };
        let first_view = view_for(&rows[0], first).unwrap();
        let second_view = view_for(&rows[1], first).unwrap();
        let other_view = view_for(&rows[2], foreign).unwrap();
        assert!(first_view == second_view);
        for view in [&first_view, &second_view, &other_view] {
            let View::Product(page) = view else {
                panic!("stored initial stage projection required");
            };
            assert_eq!(page.revision(), 1);
            assert_eq!(page.realm_revision(), 1);
            assert_eq!(page.qualified_display(), ContentStage::Level86);
            assert_eq!(page.release_display(), ContentStage::Level86);
            assert_eq!(page.effective_display(), ContentStage::Level86);
            let [initial, later] = page.chains();
            assert_eq!(initial.stage(), ContentStage::Level86);
            assert_eq!(initial.task_ids(), [60005, 60006, 60007, 60008, 60001]);
            assert_eq!(initial.phase(), StagePhase::Fame);
            assert!(!initial.recovered() && initial.completed_rounds() == 0);
            assert_eq!(later.stage(), ContentStage::Level90);
            assert_eq!(later.task_ids(), [60009, 60010, 60011, 60012, 60002]);
            assert_eq!(later.phase(), StagePhase::Locked);
            assert!(!later.recovered() && later.completed_rounds() == 0);
        }
        // Actual other account data remains separate. Exercise original
        // pure codec rejects with the existing documents, never rewriting them.
        assert_eq!(view_for(&rows[0], foreign), Err(ViewError::Record));
        assert_eq!(view_for(&rows[2], first), Err(ViewError::Record));
        assert_eq!(
            decode_display(
                &rows[0].account_id,
                rows[2].id,
                &rows[2].account_id,
                Some(realm),
                Some(first),
            ),
            Err(ViewError::Owner)
        );
        assert!(capture(&mut sql) == observed && exact_roles(&mut sql) == rows);
        println!(
            "NATIVE_CAP_STAGE_STORED_ROLE_CODEC_PASS actual_stored_roles=3 same_account_two_role_projection=1 exact_initial86_both_chains=1 distinct_owner_document=1 wrong_document_rejected=2 wrong_owner_rejected=1 whole_physical_zero_write=true no_game_selection_client_display_or_entry=true"
        );
    } else if !ceiling {
        println!(
            "NATIVE_CAP_STAGE_SHARED_ACCOUNT_ROLES_PASS actual_register=2 actual_login=2 actual_ordinary_lv1_roles=3 same_account_two_roles=1 exact_shared_doc_rev1=1 distinct_owner_doc=1 role_creation_commits=3 stage_documents_zero_write=true no_game_selection_display_or_entry=true"
        );
    }
}

#[path = "stage_migration_audit_tests.rs"]
mod migration_audit;
