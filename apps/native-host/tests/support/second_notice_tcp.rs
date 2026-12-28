//! Actual ordinary own-C4 and informational marks through the existing
//! approved isolated dynamic fixture. No new authentication/entry mechanism.
use super::{Clock, fence, frame, host, join, op, request, synthetic_fixture};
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
use std::{
    net::TcpStream,
    sync::{Arc, atomic::AtomicU64},
};
const OWNER: &str = "synthetic_notice_owner";
fn snapshot(store: &NativeMysqlStore) -> NativeAccountSnapshot {
    store.account_snapshot(OWNER).unwrap()
}
fn marks(s: &NativeAccountSnapshot, id: u16) -> Value {
    s.characters
        .iter()
        .find(|r| r.id == id)
        .unwrap()
        .state()
        .unwrap()["inform_notice_2nd"]
        .clone()
}
fn same(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) {
    assert!(a.characters == b.characters && a.globals == b.globals);
    assert_eq!(a.revision, b.revision);
}
fn view(frames: &[Vec<u8>], ids: &[u8]) {
    let expected = [&[ids.len() as u8][..], ids].concat();
    let views: Vec<_> = frames
        .iter()
        .filter(|f| f.len() >= 16 && f[0] == 0 && op(f) == 426)
        .collect();
    assert!(
        views.len() == 1 && views[0][16..] == expected,
        "exact ordinary notice view"
    );
    assert!(frames.iter().all(|f| !(f[0] == 1 && op(f) == 495)));
}
fn silent(frames: &[Vec<u8>]) {
    assert!(
        frames
            .iter()
            .all(|f| !(f[0] == 0 && op(f) == 426 || f[0] == 1 && op(f) == 495))
    );
}
fn roster_fence(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
    request(stream, seq, 637, &[255]);
    let mut frames = Vec::new();
    loop {
        let f = frame(stream).expect("ordinary roster fence");
        if f[0] == 1 && op(&f) == 637 {
            assert_eq!(&f[16..], &[1, 0]);
            return frames;
        }
        frames.push(f);
        assert!(frames.len() < 1000);
    }
}
#[test]
#[ignore = "actual ordinary own C4 and C495 informational state; Actions only"]
fn native_second_notice_owned_lifecycle() {
    let db = std::env::var("CN100_NOTICE_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("notice_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_NOTICE_DB_USER").unwrap();
    let password = std::env::var("CN100_NOTICE_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_NOTICE_DB_PORT")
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
    let mut roles = Vec::new();
    for (label, notices) in [
        ("NoticeA", json!([9, 3, 9, -1, 255])),
        ("NoticeB", json!([17])),
    ] {
        let name = NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            label,
        )
        .unwrap();
        let mut row = store
            .create_character(OWNER, &name, 0, 0, 50, seconds)
            .unwrap()
            .unwrap();
        roles.push(row.id);
        row.level = 100;
        let mut state = row.state().unwrap();
        state["level"] = json!(100);
        state["exp"] = json!(experience_for_level(100).unwrap());
        state["tutorial_finished"] = json!(true);
        state["inform_notice_2nd"] = notices;
        row.state_json = state.to_string();
        let before = snapshot(&store);
        store
            .save_native_character_no_cera_delta_stage(&before, &row)
            .unwrap();
    }
    let (a, b) = (roles[0], roles[1]);
    let account = snapshot(&store).account;
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
    view(&entry, &[3, 9]);
    let _ = fence(&mut stream, &mut seq);
    let _ = fence(&mut stream, &mut seq);
    let before = snapshot(&store);
    assert!(marks(&before, a) == json!([9, 3, 9, -1, 255]) && marks(&before, b) == json!([17]));
    request(&mut stream, &mut seq, 495, &3u32.to_le_bytes());
    view(&fence(&mut stream, &mut seq), &[3, 9]);
    same(&before, &snapshot(&store));
    request(&mut stream, &mut seq, 495, &255u32.to_le_bytes());
    silent(&fence(&mut stream, &mut seq));
    same(&before, &snapshot(&store));
    request(&mut stream, &mut seq, 495, &[1, 0, 0]);
    silent(&fence(&mut stream, &mut seq));
    same(&before, &snapshot(&store));
    request(&mut stream, &mut seq, 495, &0u32.to_le_bytes());
    view(&fence(&mut stream, &mut seq), &[0, 3, 9]);
    let first = snapshot(&store);
    assert!(marks(&first, a) == json!([0, 3, 9]) && marks(&first, b) == json!([17]));
    assert_eq!(first.revision, before.revision + 1);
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
    sql.query_drop("CREATE TRIGGER synthetic_notice_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback'").unwrap();
    request(&mut stream, &mut seq, 495, &254u32.to_le_bytes());
    silent(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
    sql.query_drop("DROP TRIGGER synthetic_notice_rollback")
        .unwrap();
    drop(sql);
    request(&mut stream, &mut seq, 495, &254u32.to_le_bytes());
    view(&fence(&mut stream, &mut seq), &[0, 3, 9, 254]);
    let second = snapshot(&store);
    assert!(marks(&second, a) == json!([0, 3, 9, 254]) && marks(&second, b) == json!([17]));
    assert_eq!(second.revision, first.revision + 1);
    // Standard authorized return to roster, not selected Town.
    request(&mut stream, &mut seq, 7, &[]);
    let returned = roster_fence(&mut stream, &mut seq);
    assert!(returned.iter().any(|f| f[0] == 1 && op(f) == 7));
    let roster = snapshot(&store);
    request(&mut stream, &mut seq, 495, &42u32.to_le_bytes());
    silent(&roster_fence(&mut stream, &mut seq));
    same(&roster, &snapshot(&store));
    drop(stream);
    game.stop();
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (stream, _, entry) = join(addr, store.clone(), pending, &account, now);
    view(&entry, &[0, 3, 9, 254]);
    let final_state = snapshot(&store);
    assert!(
        marks(&final_state, a) == json!([0, 3, 9, 254]) && marks(&final_state, b) == json!([17])
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SECOND_NOTICE_LOCAL_PASS commits=2 duplicate_zero_write=1 silent_denials=3 sql_rollbacks=1 relogins=1 private_roles=true"
    );
}
