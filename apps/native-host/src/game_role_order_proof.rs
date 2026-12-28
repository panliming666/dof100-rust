//! Owner-local role placement through the existing authenticated loopback test
//! fixture, with no change to authentication or real account state.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::json;
fn body(swap: bool, before: bool, source: u32, target_fixed: bool, target: u32) -> Vec<u8> {
    let offset = if swap { 1 } else { 2 };
    let mut result = vec![0; 16];
    result[0] = u8::from(swap);
    if !swap {
        result[1] = u8::from(before);
    }
    result[offset + 1..offset + 5].copy_from_slice(&source.to_le_bytes());
    result[offset + 5] = u8::from(target_fixed);
    result[offset + 6..offset + 10].copy_from_slice(&target.to_le_bytes());
    result
}
fn ordered(stream: &mut TcpStream, seq: &mut u16, body: &[u8]) -> bool {
    request(stream, seq, 295, body);
    let frames = barrier(stream, seq);
    let result: Vec<_> = frames
        .iter()
        .filter(|frame| frame[..3] == [1, 39, 1])
        .collect();
    assert_eq!(result.len(), 1);
    match &result[0][16..] {
        [1, 0, 0, 0, 0, 0, 0, 0] => true,
        [0, 19, 0, 0, 0, 0, 0, 0] => false,
        other => panic!("unexpected order result {other:?}"),
    }
}
#[test]
#[ignore = "normal login fixture, loopback native character order, isolated MySQL CI only"]
fn native_role_order_tcp() {
    let db = std::env::var("RUST_ROLE_ORDER_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_role_order_tcp_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let owner = "weekly_roster_owner";
    let now = 1_798_300_800_000u64;
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":"economy-test-only"})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let mut ids = Vec::new();
    for name in ["OrderA", "OrderB", "OrderC"] {
        let role = NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            name,
        )
        .unwrap();
        ids.push(
            store
                .create_character(owner, &role, 0, 0, 50, (now / 1000) as i64)
                .unwrap()
                .unwrap()
                .id,
        );
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut active, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee81", now);
    let (mut stale, mut stale_seq) =
        join(addr, store.clone(), pending.clone(), "aabbccddee82", now);
    let baseline = store.characters(owner).unwrap();
    let revision = store.world_revision().unwrap();
    let swap = body(true, false, 0, false, 2);
    let sent = seq;
    assert!(ordered(&mut active, &mut seq, &swap));
    assert_eq!(
        store
            .characters(owner)
            .unwrap()
            .iter()
            .map(|row| row.id)
            .collect::<Vec<_>>(),
        vec![ids[2], ids[1], ids[0]]
    );
    assert_eq!(store.world_revision().unwrap(), revision + 1);
    let mut retransmission = sent;
    assert!(ordered(&mut active, &mut retransmission, &swap));
    assert_eq!(
        store.world_revision().unwrap(),
        revision + 1,
        "same sequence is a replay, not a second swap"
    );
    assert!(!ordered(&mut stale, &mut stale_seq, &swap));
    assert_eq!(
        store.world_revision().unwrap(),
        revision + 1,
        "stale roster must not move another role"
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    sql.query_drop("CREATE TRIGGER role_order_tcp_no_insert BEFORE INSERT ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='role order local rollback'").unwrap();
    let sent = seq;
    assert!(!ordered(&mut active, &mut seq, &swap));
    assert_eq!(store.world_revision().unwrap(), revision + 1);
    sql.query_drop("DROP TRIGGER role_order_tcp_no_insert")
        .unwrap();
    let mut retry = sent;
    assert!(
        ordered(&mut active, &mut retry, &swap),
        "failed physical commit remains retryable"
    );
    assert_eq!(store.world_revision().unwrap(), revision + 2);
    let favorite = body(false, false, 1, true, 5);
    assert!(ordered(&mut active, &mut seq, &favorite));
    let fresh = store.characters(owner).unwrap();
    assert_eq!(fresh[1].favorite_slot, 5);
    for row in &fresh {
        let old = baseline.iter().find(|old| old.id == row.id).unwrap();
        assert_eq!(old.state_json, row.state_json);
    }
    assert_eq!(fresh.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
    drop(stale);
    drop(active);
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let (mut stream, mut seq) = join(addr, reopened.clone(), pending, "aabbccddee83", now);
    request(&mut stream, &mut seq, 8, &[]);
    let frames = barrier(&mut stream, &mut seq);
    let roster = frames.iter().find(|f| f[..3] == [0, 2, 0]).unwrap();
    assert_eq!(
        &roster[16..],
        &roster_body(&fresh, 50, (now / 1000) as i64).unwrap()
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_CHARACTER_ORDER_TCP_PASS authenticated=true stale=true replay=true retry=true relogin=true"
    );
}
