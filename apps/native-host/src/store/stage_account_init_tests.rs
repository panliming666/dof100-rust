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
