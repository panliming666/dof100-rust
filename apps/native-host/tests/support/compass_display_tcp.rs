//! Legitimate own C4 through the previously approved isolated normal fixture.
//! Original compass raw copies are generated only by the source test oracle,
//! then installed as existing synthetic holdings in this disposable schema.
use super::{Clock, fence, host, join, op, synthetic_fixture};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::{
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_level_progression::experience_for_level,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicU64};
const OWNER: &str = "synthetic_compass_owner";
fn snapshot(store: &NativeMysqlStore) -> NativeAccountSnapshot {
    store.account_snapshot(OWNER).unwrap()
}
fn held(snapshot: &NativeAccountSnapshot, id: u16) -> Option<Value> {
    snapshot
        .characters
        .iter()
        .find(|r| r.id == id)
        .unwrap()
        .state()
        .unwrap()
        .get("miang_compasses")
        .cloned()
}
fn source_fixture() -> Value {
    let path = std::env::var_os("CN100_COMPASS_SOURCE_FIXTURE").expect("private source fixture");
    let meta = std::fs::metadata(&path).unwrap();
    assert!(meta.is_file() && meta.len() < 64 * 1024);
    let pure: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(pure["Format"] == 1 && pure["Source"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert_eq!(pure["Rows"].as_array().unwrap().len(), 3);
    assert_eq!(pure["Other"].as_array().unwrap().len(), 1);
    pure
}
fn exact_view(frames: &[Vec<u8>], expected: &Value) {
    let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
    let rows: Vec<_> = frames
        .iter()
        .filter(|f| f.len() > 16 && f[0] == 0 && op(f) == 13 && f[16] == 48)
        .collect();
    assert!(rows.len() == 1, "single existing compass view");
    assert!(rows[0][16..] == expected, "original compass view parity");
}
fn preserve(sql: &mut Conn) {
    // This disposable-db guard permits ordinary source selection/day writes,
    // but rejects any attempted physical mutation of either role's compass
    // field throughout actual C4 and shutdown. It is never installed outside
    // this exact randomly initialized synthetic schema.
    sql.query_drop("CREATE TRIGGER synthetic_compass_readonly BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.state_json')),'$.miang_compasses') <=> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.state_json')),'$.miang_compasses')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated display changed compass state'; END IF; END").unwrap();
}
fn unguard(sql: &mut Conn) {
    sql.query_drop("DROP TRIGGER synthetic_compass_readonly")
        .unwrap();
}
#[test]
#[ignore = "actual normal own C4 using isolated source-generated existing compass copies; Actions only"]
fn native_compass_existing_display() {
    let source = source_fixture();
    let db = std::env::var("CN100_COMPASS_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("compass_display_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_COMPASS_DB_USER").unwrap();
    let password = std::env::var("CN100_COMPASS_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_COMPASS_DB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let config = NativeMysqlConfig::local(
        (std::net::Ipv4Addr::LOCALHOST, port).into(),
        &db,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let now = 1_798_300_800_000u64;
    let seconds = (now / 1000) as i64;
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    assert_eq!(
        registration
            .register(
                &serde_json::to_vec(
                    &json!({"account":OWNER,"password":synthetic_fixture::login_secret()})
                )
                .unwrap(),
                seconds
            )
            .unwrap()
            .status,
        200
    );
    // Two ordinary characters belonging to the same genuinely registered
    // synthetic account. Only fixture setup installs original source holdings.
    let mut ids = Vec::new();
    for (name, other) in [("CompassA", false), ("CompassB", true)] {
        let name = NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            name,
        )
        .unwrap();
        let mut row = store
            .create_character(OWNER, &name, 0, 0, 50, seconds)
            .unwrap()
            .unwrap();
        ids.push(row.id);
        row.level = 100;
        let mut state = row.state().unwrap();
        state["level"] = json!(100);
        state["exp"] = json!(experience_for_level(100).unwrap());
        state["tutorial_finished"] = json!(true);
        if other {
            state["miang_compasses"] = source["Other"].clone();
        }
        row.state_json = state.to_string();
        let before = snapshot(&store);
        store
            .save_native_character_no_cera_delta_stage(&before, &row)
            .unwrap();
    }
    let (a, b) = (ids[0], ids[1]);
    let before = snapshot(&store);
    assert!(held(&before, a).is_none());
    assert!(held(&before, b).as_ref() == Some(&source["Other"]));
    let account = before.account;
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password))
            .prefer_socket(false),
    )
    .unwrap();
    preserve(&mut sql);
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
    exact_view(&entry, &source["Empty"]);
    let _ = fence(&mut stream, &mut seq);
    let after = snapshot(&store);
    assert!(held(&after, a).is_none());
    assert!(held(&after, b).as_ref() == Some(&source["Other"]));
    drop(stream);
    game.stop();
    unguard(&mut sql);
    // Install the actual source-generated pre-existing copies in only A;
    // this fixture setup is not a gameplay acquisition or tested reward.
    let before = snapshot(&store);
    let mut row = before
        .characters
        .iter()
        .find(|r| r.id == a)
        .unwrap()
        .clone();
    let mut state = row.state().unwrap();
    state["miang_compasses"] = source["Rows"].clone();
    row.state_json = state.to_string();
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    preserve(&mut sql);
    for _ in 0..2 {
        let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
        let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
        exact_view(&entry, &source["Expected"]);
        let _ = fence(&mut stream, &mut seq);
        let after = snapshot(&store);
        assert!(held(&after, a).as_ref() == Some(&source["Rows"]));
        assert!(held(&after, b).as_ref() == Some(&source["Other"]));
        drop(stream);
        game.stop();
    }
    let after = snapshot(&store);
    assert!(held(&after, a).as_ref() == Some(&source["Rows"]));
    assert!(held(&after, b).as_ref() == Some(&source["Other"]));
    unguard(&mut sql);
    println!(
        "NATIVE_COMPASS_READONLY_PASS entries=3 existing_rows=3 other_role_isolated=true source_bytes=exact physical_compass_writes=zero relogin=true"
    );
}
