//! Normal isolated own deterministic material exchange. Reuses already approved ordinary
//! local host and dynamic synthetic login fixture; no new transport helper.
use super::{Clock, fence, host, join, op, request, synthetic_fixture};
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
use serde_json::json;
use std::sync::{Arc, atomic::AtomicU64};
const OWNER: &str = "synthetic_liquid_owner";
const NORMAL: u32 = 10163130;
const GRADE75: u32 = 10163131;
const FIXED: u32 = 10163134;
fn snapshot(store: &NativeMysqlStore) -> NativeAccountSnapshot {
    store.account_snapshot(OWNER).unwrap()
}
fn same(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) {
    assert!(a.characters == b.characters && a.globals == b.globals);
    assert_eq!(a.revision, b.revision);
}
fn count(s: &NativeAccountSnapshot, item: u32) -> i64 {
    s.characters[0].state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == item)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn soul(s: &NativeAccountSnapshot, n: i64) {
    assert_eq!(s.globals["AccountFixedMaterials"][OWNER]["Counts"][10], n);
}
fn body(product: u32, item: u32, slot: u32, count: u32) -> Vec<u8> {
    let mut b = product.to_le_bytes().to_vec();
    b.extend(1u16.to_le_bytes());
    for v in [item, slot, count] {
        b.extend(v.to_le_bytes());
    }
    b
}
fn deny(frames: &[Vec<u8>]) {
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1412 && f[16..] == [0, 3, 0])
    );
    assert!(frames.iter().all(|f| !(f[0] == 0 && op(f) == 14)));
}
fn made(frames: &[Vec<u8>], slots: usize) {
    let r: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 0 && op(f) == 14) || (f[0] == 1 && op(f) == 1412))
        .collect();
    assert_eq!(r.len(), slots + 1);
    assert_eq!(&r[slots][16..], &[1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(r[..slots].iter().all(|f| op(f) == 14));
}
#[test]
#[ignore = "actual isolated ordinary own C4 and materials; Actions only"]
fn native_epic_liquid_owned_exchange() {
    let db = std::env::var("CN100_LIQUID_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("epic_liquid_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_LIQUID_DB_USER").unwrap();
    let password = std::env::var("CN100_LIQUID_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_LIQUID_DB_PORT")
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
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "LiquidA",
    )
    .unwrap();
    let mut row = store
        .create_character(OWNER, &name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    row.level = 100;
    let mut state = row.state().unwrap();
    state["level"] = json!(100);
    state["exp"] = json!(experience_for_level(100).unwrap());
    state["tutorial_finished"] = json!(true);
    let bag = state["inventory"].as_array_mut().unwrap();
    bag.retain(|r| !matches!(r[0].as_i64(), Some(145..=147)));
    bag.extend([
        json!([145, 3019, 1500]),
        json!([146, 3137, 100]),
        json!([147, 10163136, 2]),
    ]);
    row.state_json = state.to_string();
    let before = snapshot(&store);
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let before = snapshot(&store);
    let row = before.characters[0].clone();
    let mut globals = before.globals.clone();
    globals["AccountFixedMaterials"][OWNER] =
        json!({"Version":1,"Revision":1,"Counts":[0,0,0,0,0,0,0,0,0,0,2,0]});
    store
        .save_native_world_stage(&before, &row, &globals, true)
        .unwrap();
    let account = snapshot(&store).account;
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
    assert!(entry.iter().all(|f| op(f) != 1346));
    let _ = fence(&mut stream, &mut seq);
    let _ = fence(&mut stream, &mut seq);
    let base = snapshot(&store);
    soul(&base, 2);
    assert_eq!(count(&base, 3019), 1500);
    request(&mut stream, &mut seq, 1412, &body(NORMAL, 3019, 145, 749));
    deny(&fence(&mut stream, &mut seq));
    same(&base, &snapshot(&store));
    let mut replay = seq;
    request(&mut stream, &mut seq, 1412, &body(NORMAL, 3019, 145, 750));
    made(&fence(&mut stream, &mut seq), 2);
    let first = snapshot(&store);
    assert_eq!(count(&first, 3019), 750);
    assert_eq!(count(&first, NORMAL), 1);
    soul(&first, 2);
    request(
        &mut stream,
        &mut replay,
        1412,
        &body(NORMAL, 3019, 145, 750),
    );
    deny(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
    request(&mut stream, &mut seq, 1412, &body(GRADE75, 3137, 146, 49));
    deny(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
    request(&mut stream, &mut seq, 1412, &body(GRADE75, 3137, 146, 50));
    made(&fence(&mut stream, &mut seq), 2);
    let second = snapshot(&store);
    assert_eq!(count(&second, 3137), 50);
    assert_eq!(count(&second, GRADE75), 1);
    request(
        &mut stream,
        &mut seq,
        1412,
        &body(10163132, 10163136, 147, 1),
    );
    deny(&fence(&mut stream, &mut seq));
    same(&second, &snapshot(&store));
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
    sql.query_drop("CREATE TRIGGER synthetic_liquid_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback'").unwrap();
    request(&mut stream, &mut seq, 1412, &body(FIXED, 10163136, 147, 1));
    deny(&fence(&mut stream, &mut seq));
    same(&second, &snapshot(&store));
    sql.query_drop("DROP TRIGGER synthetic_liquid_rollback")
        .unwrap();
    drop(sql);
    request(&mut stream, &mut seq, 1412, &body(FIXED, 10163136, 147, 1));
    made(&fence(&mut stream, &mut seq), 3);
    let third = snapshot(&store);
    assert_eq!(count(&third, 10163136), 1);
    assert_eq!(count(&third, FIXED), 1);
    soul(&third, 1);
    drop(stream);
    game.stop();
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (stream, _, entry) = join(addr, store.clone(), pending, &account, now);
    let page = entry.iter().find(|f| f[0] == 0 && op(f) == 1346).unwrap();
    assert_eq!(page.len(), 48);
    assert_eq!(&page[24..28], &(-1i32).to_le_bytes());
    assert_eq!(page[33], 0);
    let final_state = snapshot(&store);
    soul(&final_state, 1);
    for item in [NORMAL, GRADE75, FIXED] {
        assert_eq!(count(&final_state, item), 1);
    }
    drop(stream);
    game.stop();
    println!(
        "NATIVE_EPIC_LIQUID_LOCAL_PASS commits=3 denied=5 sql_rollbacks=1 relogins=1 exact_costs=true"
    );
}
