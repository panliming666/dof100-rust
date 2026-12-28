//! Normal isolated own catalog exchange. Reuses already approved ordinary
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
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicU64};
const OWNER: &str = "synthetic_epic_owner";
const A: u32 = 450004;
const B: u32 = 100050817;
const PIECE_A: &str = "10300000";
const PIECE_B: &str = "490012803";
fn snapshot(store: &NativeMysqlStore) -> NativeAccountSnapshot {
    store.account_snapshot(OWNER).unwrap()
}
fn same(before: &NativeAccountSnapshot, after: &NativeAccountSnapshot) {
    assert!(before.characters == after.characters);
    assert!(before.globals == after.globals);
    assert_eq!(before.revision, after.revision);
}
fn count(snapshot: &NativeAccountSnapshot, item: u32) -> i64 {
    snapshot.characters[0].state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == item)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn pieces(snapshot: &NativeAccountSnapshot) -> &Value {
    &snapshot.globals["AdventureAccounts"][OWNER]["EpicPieces"]
}
fn costs(snapshot: &NativeAccountSnapshot, legendary: i64, epic: i64) {
    assert_eq!(
        snapshot.globals["AccountFixedMaterials"][OWNER]["Counts"][10],
        legendary
    );
    assert_eq!(
        snapshot.globals["AccountFixedMaterials"][OWNER]["Counts"][11],
        epic
    );
}
fn page(frames: &[Vec<u8>], rows: &[(u32, u32)]) {
    let mut body = vec![0];
    body.extend((rows.len() as u32).to_le_bytes());
    for &(id, count) in rows {
        body.extend(id.to_le_bytes());
        body.extend(count.to_le_bytes());
    }
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 0 && op(f) == 1140 && f[16..] == body)
    );
}
fn denied(frames: &[Vec<u8>]) {
    assert!(
        frames
            .iter()
            .any(|f| f.len() >= 16 && f[0] == 1 && op(f) == 780 && f[16..] == [0, 3, 0])
    );
    assert!(frames.iter().all(|f| !(f[0] == 0 && op(f) == 1140)));
}
fn made(frames: &[Vec<u8>], rows: &[(u32, u32)]) {
    let relevant: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 0 && matches!(op(f), 14 | 1140)) || (f[0] == 1 && op(f) == 780))
        .collect();
    assert_eq!(
        relevant.iter().map(|f| op(f)).collect::<Vec<_>>(),
        [14, 14, 14, 1140, 780]
    );
    let slots: Vec<_> = relevant[..3]
        .iter()
        .map(|f| u16::from_le_bytes(f[19..21].try_into().unwrap()))
        .collect();
    assert!((9..=40).contains(&slots[0]));
    assert_eq!(&slots[1..], &[373, 374]);
    assert_eq!(&relevant[4][16..], &[1]);
    page(frames, rows);
}
#[test]
#[ignore = "actual isolated ordinary own C4 and C780; Actions only"]
fn native_epic_catalog_owned_exchange() {
    let db = std::env::var("CN100_EPIC_RUST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("epic_catalog_rs_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_EPIC_DB_USER").unwrap();
    let password = std::env::var("CN100_EPIC_DB_PASSWORD").unwrap();
    let port: u16 = std::env::var("CN100_EPIC_DB_PORT")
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
        "EpicA",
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
    row.state_json = state.to_string();
    let before = snapshot(&store);
    store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let before = snapshot(&store);
    let row = before.characters[0].clone();
    let mut globals = before.globals.clone();
    if globals["AdventureAccounts"].is_null() {
        globals["AdventureAccounts"] = json!({});
    }
    if globals["AdventureAccounts"][OWNER].is_null() {
        globals["AdventureAccounts"][OWNER] = json!({});
    }
    globals["AdventureAccounts"][OWNER]["EpicPieces"] = json!({PIECE_A:2000,PIECE_B:1000});
    globals["AccountFixedMaterials"][OWNER] =
        json!({"Version":1,"Revision":1,"Counts":[0,0,0,0,0,0,0,0,0,0,48,29]});
    store
        .save_native_world_stage(&before, &row, &globals, true)
        .unwrap();
    let account = snapshot(&store).account;
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (mut stream, mut seq, entry) = join(addr, store.clone(), pending, &account, now);
    page(&entry, &[(10300000, 2000), (490012803, 1000)]);
    let _ = fence(&mut stream, &mut seq);
    let _ = fence(&mut stream, &mut seq);
    let base = snapshot(&store);
    costs(&base, 48, 29);
    assert_eq!(pieces(&base)[PIECE_A], 2000);
    request(&mut stream, &mut seq, 780, &1u32.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&base, &snapshot(&store));
    let used = seq;
    request(&mut stream, &mut seq, 780, &A.to_le_bytes());
    made(
        &fence(&mut stream, &mut seq),
        &[(10300000, 1000), (490012803, 1000)],
    );
    let first = snapshot(&store);
    costs(&first, 36, 17);
    assert_eq!(count(&first, A), 1);
    assert_eq!(first.revision, base.revision + 1);
    let mut replay = used;
    request(&mut stream, &mut replay, 780, &A.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
    request(&mut stream, &mut seq, 780, &450013u32.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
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
    sql.query_drop("CREATE TRIGGER synthetic_epic_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated catalog rollback'").unwrap();
    request(&mut stream, &mut seq, 780, &B.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&first, &snapshot(&store));
    sql.query_drop("DROP TRIGGER synthetic_epic_rollback")
        .unwrap();
    drop(sql);
    request(&mut stream, &mut seq, 780, &B.to_le_bytes());
    made(&fence(&mut stream, &mut seq), &[(10300000, 1000)]);
    let second = snapshot(&store);
    costs(&second, 0, 0);
    assert_eq!(count(&second, A), 1);
    assert_eq!(count(&second, B), 1);
    assert_eq!(second.revision, first.revision + 1);
    request(&mut stream, &mut seq, 780, &A.to_le_bytes());
    denied(&fence(&mut stream, &mut seq));
    same(&second, &snapshot(&store));
    drop(stream);
    game.stop();
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (stream, _, entry) = join(addr, store.clone(), pending, &account, now);
    page(&entry, &[(10300000, 1000)]);
    let loaded = snapshot(&store);
    costs(&loaded, 0, 0);
    assert_eq!(count(&loaded, A), 1);
    assert_eq!(count(&loaded, B), 1);
    assert_eq!(pieces(&loaded)[PIECE_A], 1000);
    assert!(pieces(&loaded).get(PIECE_B).is_none());
    drop(stream);
    game.stop();
    println!(
        "NATIVE_EPIC_CATALOG_LOCAL_PASS commits=2 denied=5 sql_rollbacks=1 relogins=1 exact_costs=true"
    );
}
