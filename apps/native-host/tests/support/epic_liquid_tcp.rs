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

#[test]
#[ignore = "isolated ordinary owned level55 C4 and source C1409 target readback; Actions only"]
fn native_epic_target_owned_selection() {
    let db = std::env::var("CN100_TARGET_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("epic_target_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_TARGET_DB_USER").unwrap();
    assert!(
        user.strip_prefix("epic_")
            .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("CN100_TARGET_DB_PASSWORD").unwrap();
    assert!(password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let port: u16 = std::env::var("CN100_TARGET_DB_PORT")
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
    let now = 1_798_300_800_000_u64;
    let seconds = (now / 1000) as i64;
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    let other = "synthetic_target_foreign";
    for owner in [OWNER, other] {
        assert_eq!(
            registration
                .register(
                    &serde_json::to_vec(&json!({"account":owner,
            "password":synthetic_fixture::login_secret()}))
                    .unwrap(),
                    seconds
                )
                .unwrap()
                .status,
            200
        );
    }
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let role_name = NativeEncodedRoleName::from_decoded(profile, "TargetA").unwrap();
    let mut role = store
        .create_character(OWNER, &role_name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let sibling_name = NativeEncodedRoleName::from_decoded(profile, "TargetB").unwrap();
    let sibling = store
        .create_character(OWNER, &sibling_name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let foreign_name = NativeEncodedRoleName::from_decoded(profile, "TargetC").unwrap();
    let foreign = store
        .create_character(other, &foreign_name, 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    // Existing source-valid ordinary level55 role, exact source experience.
    // New role registration and C4 still run their ordinary real host flow.
    role.level = 55;
    let mut state = role.state().unwrap();
    state["level"] = json!(55);
    state["exp"] = json!(experience_for_level(55).unwrap());
    state["tutorial_finished"] = json!(true);
    role.state_json = state.to_string();
    let prior = snapshot(&store);
    store
        .save_native_character_no_cera_delta_stage(&prior, &role)
        .unwrap();
    let before = snapshot(&store);
    let current = before
        .characters
        .iter()
        .find(|r| r.id == role.id)
        .unwrap()
        .clone();
    let mut globals = before.globals.clone();
    // Existing canonical *empty* shared-material documents, not material or
    // privilege grants. C1409 never increments or decrements these records.
    for owner in [OWNER, other] {
        globals["AccountFixedMaterials"][owner] =
            json!({"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]});
    }
    store
        .save_native_world_stage(&before, &current, &globals, true)
        .unwrap();
    let account = snapshot(&store).account;
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
    assert!(entry.iter().all(|f| op(f) != 1346));
    let _ = fence(&mut stream, &mut seq);
    let base = snapshot(&store);
    let selected = base.characters.iter().find(|r| r.id == role.id).unwrap();
    assert_eq!(selected.level, 55);
    assert!(selected.state().unwrap().get("epic_production").is_none());
    let foreign_before = store.account_snapshot(other).unwrap();
    assert_eq!(foreign_before.characters[0].id, foreign.id);
    let denied = |frames: &[Vec<u8>]| {
        let replies = frames
            .iter()
            .filter(|f| f[0] == 1 && op(f) == 1409)
            .collect::<Vec<_>>();
        assert_eq!(replies.len(), 1);
        assert_eq!(&replies[0][16..], &[0, 3, 0]);
        assert!(
            frames
                .iter()
                .all(|f| !(f[0] == 0 && matches!(op(f), 13 | 14 | 916 | 1346)))
        );
    };
    let target = 101000747_i32;
    for request_body in [
        vec![1, 2, 3],
        102000532_i32.to_le_bytes().to_vec(),
        0_i32.to_le_bytes().to_vec(),
    ] {
        request(&mut stream, &mut seq, 1409, &request_body);
        denied(&fence(&mut stream, &mut seq));
        same(&base, &snapshot(&store));
    }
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
    sql.query_drop("CREATE TRIGGER synthetic_target_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated target rollback'").unwrap();
    request(&mut stream, &mut seq, 1409, &target.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    sql.query_drop("DROP TRIGGER synthetic_target_rollback")
        .unwrap();
    same(&base, &snapshot(&store));
    let mut replay = seq;
    request(&mut stream, &mut seq, 1409, &target.to_le_bytes());
    let frames = fence(&mut stream, &mut seq);
    let replies = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == 1409)
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 1);
    let mut ack = vec![1];
    ack.extend(target.to_le_bytes());
    ack.extend([0; 4]);
    assert_eq!(&replies[0][16..], &ack);
    assert!(
        frames
            .iter()
            .all(|f| !(f[0] == 0 && matches!(op(f), 13 | 14 | 916 | 1346)))
    );
    let after = snapshot(&store);
    assert_eq!(after.revision, base.revision + 1);
    assert_eq!(after.globals, base.globals);
    let mut changed = after
        .characters
        .iter()
        .find(|r| r.id == role.id)
        .unwrap()
        .state()
        .unwrap();
    let machine = changed
        .as_object_mut()
        .unwrap()
        .remove("epic_production")
        .unwrap();
    assert_eq!(machine["Target"], target);
    assert_eq!(machine["Charge"], 0);
    assert_eq!(machine["Used"], 0);
    assert_eq!(machine["SinceBig"], 0);
    assert_eq!(machine["SpecialMade"], 0);
    assert_eq!(changed, selected.state().unwrap());
    assert_eq!(
        after.characters.iter().find(|r| r.id == sibling.id),
        base.characters.iter().find(|r| r.id == sibling.id)
    );
    assert_eq!(
        store.account_snapshot(other).unwrap().characters,
        foreign_before.characters
    );
    request(&mut stream, &mut replay, 1409, &target.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&after, &snapshot(&store));
    request(&mut stream, &mut seq, 1409, &101020693_i32.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&after, &snapshot(&store));
    drop(sql);
    drop(stream);
    game.stop();
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (stream, _, entry) = join(addr, store.clone(), pending, &account, now);
    let pages = entry
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 1346)
        .collect::<Vec<_>>();
    assert_eq!(pages.len(), 1);
    let mut expected = vec![0; 32];
    expected[..2].copy_from_slice(&role.id.to_le_bytes());
    expected[8..12].copy_from_slice(&target.to_le_bytes());
    assert_eq!(&pages[0][16..], &expected);
    let reloaded = snapshot(&store);
    assert_eq!(
        reloaded
            .characters
            .iter()
            .find(|r| r.id == role.id)
            .unwrap()
            .state()
            .unwrap()["epic_production"],
        machine
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_EPIC_TARGET_LOCAL_PASS commits=1 invalid=3 rollback=1 duplicate=2 relogin=1 metadata_only=true"
    );
}
