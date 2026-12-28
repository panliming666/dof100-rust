//! Standalone weapon rental for the existing factory policy and authenticated
//! synthetic role only. Verify no permanent item or extra entitlement.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
fn rent(stream: &mut TcpStream, seq: &mut u16, body: &[u8], success: bool, town: bool) {
    request(stream, seq, 485, body);
    let frames = barrier(stream, seq);
    let ack = frames.iter().position(|f| f[..3] == [1, 229, 1]).unwrap();
    assert_eq!(
        &frames[ack][16..],
        if success { &[1, 0][..] } else { &[0, 1, 0][..] }
    );
    let rows: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[..3] == [0, 13, 0])
        .collect();
    assert_eq!(rows.len(), if town { 2 } else { 0 });
    if town {
        assert!(rows[0].0 < rows[1].0 && rows[1].0 < ack);
        assert_eq!(rows[0].1[16], 3);
        assert_eq!(rows[1].1[16], 0);
        let feedback: Vec<_> = frames
            .iter()
            .enumerate()
            .filter(|(_, f)| f[..3] == [0, 232, 1])
            .collect();
        assert_eq!(feedback.len(), 2);
        assert!(feedback[0].0 > ack && feedback[1].0 > feedback[0].0);
    }
}
#[test]
#[ignore = "fresh synthetic authenticated loopback MySQL only"]
fn native_pc_weapon_tcp() {
    let db = std::env::var("RUST_PC_WEAPON_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_pc_weapon_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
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
    let seconds = (now / 1000) as i64;
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":"economy-test-only"})).unwrap(),
            seconds
        )
        .unwrap()
        .status,
        200
    );
    let name = |value: &str| {
        NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            value,
        )
        .unwrap()
    };
    let mut row = store
        .create_character(owner, &name("RentA"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let sibling = store
        .create_character(owner, &name("RentB"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    state["inventory"] = json!([[9, 401000096, 1], [65, 8474, 2]]);
    state["inventory_locks"] = json!({"11":false});
    row.state_json = state.to_string();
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
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:raw WHERE character_id=:id",
        params! {"raw"=>serde_json::to_string(&row).unwrap(),"id"=>row.id},
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20191,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccdedc01", now);
    rent(&mut stream, &mut seq, &[1, 1, 0, 0], false, false);
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let frames = barrier(&mut stream, &mut seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    let initial = store.account_snapshot(owner).unwrap();
    rent(&mut stream, &mut seq, &[1, 1, 0], false, true);
    rent(&mut stream, &mut seq, &[1, 1, 0, 5], false, true);
    assert_eq!(
        initial.characters,
        store.account_snapshot(owner).unwrap().characters
    );
    sql.query_drop("CREATE TRIGGER pc_weapon_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rental rollback'").unwrap();
    rent(&mut stream, &mut seq, &[1, 1, 0, 0], false, true);
    assert_eq!(
        initial.characters,
        store.account_snapshot(owner).unwrap().characters
    );
    sql.query_drop("DROP TRIGGER pc_weapon_tcp_fault").unwrap();
    rent(&mut stream, &mut seq, &[1, 1, 0, 0], true, true);
    let first = store.account_snapshot(owner).unwrap();
    let state = first
        .characters
        .iter()
        .find(|r| r.id == row.id)
        .unwrap()
        .state()
        .unwrap();
    assert_eq!(
        state["inventory"],
        json!([[9, 401000096, 1], [10, 401000096, 1], [65, 8474, 2]])
    );
    assert!(state["equipment_craft"].get("9").is_none());
    let mark = &state["equipment_craft"]["10"];
    assert_eq!(mark["Item"], 401000096);
    assert_eq!(mark["Upgrade"], 7);
    assert_eq!(mark["Forge"], 3);
    let end = mark["GrowthUntil"].as_u64().unwrap();
    assert!(end > seconds as u64 && end - seconds as u64 <= 86400);
    assert_eq!(mark["NoDisassembly"], true);
    assert_eq!(mark["NoEpicExchange"], true);
    assert!(mark.get("PrivilegeLease").is_none());
    rent(&mut stream, &mut seq, &[1, 1, 0, 0], false, true);
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        first.characters
    );
    rent(&mut stream, &mut seq, &[1, 1, 0, 1], true, true);
    let swapped = store.account_snapshot(owner).unwrap();
    let active = swapped.characters.iter().find(|r| r.id == row.id).unwrap();
    let state = active.state().unwrap();
    assert_eq!(
        state["inventory"],
        json!([[9, 401000096, 1], [10, 401010090, 1], [65, 8474, 2]])
    );
    assert_eq!(state["equipment_craft"]["10"]["GrowthUntil"], end);
    assert_eq!(
        swapped.characters.iter().find(|r| r.id == sibling.id),
        initial.characters.iter().find(|r| r.id == sibling.id)
    );
    assert_eq!(
        swapped.globals["PcRoomClaims"],
        initial.globals["PcRoomClaims"]
    );
    assert_eq!(
        swapped.globals["PremiumExpirations"],
        initial.globals["PremiumExpirations"]
    );
    drop(stream);
    game.stop();
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let pending2 = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let after = (end + 1) * 1000;
    let game = NativeGameServer::start_with_clock(
        listener,
        reopened.clone(),
        pending2.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20192,
            roster_slots: 50,
        },
        Arc::new(Clock(after)),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, reopened.clone(), pending2, "aabbccdedc02", after);
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let frames = barrier(&mut stream, &mut seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    let expired = reopened.account_snapshot(owner).unwrap();
    let active = expired.characters.iter().find(|r| r.id == row.id).unwrap();
    let visible =
        crate::inventory::rows_at(&active.state().unwrap(), (after / 1000) as i64).unwrap();
    assert!(!visible.iter().any(|r| r.1 == 401010090));
    assert!(visible.iter().any(|r| r.1 == 401000096 && r.0 == 9));
    rent(&mut stream, &mut seq, &[1, 1, 0, 2], true, true);
    let renewed = reopened.account_snapshot(owner).unwrap();
    let state = renewed
        .characters
        .iter()
        .find(|r| r.id == row.id)
        .unwrap()
        .state()
        .unwrap();
    assert_eq!(state["equipment_craft"]["10"]["Item"], 401020087);
    assert_eq!(state["equipment_craft"]["10"]["GrowthUntil"], end + 86400);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_PC_WEAPON_TCP_PASS authenticated=true configured-grade=true rollback=true ordinary-preserved=true swap=true expiry=true reopen=true"
    );
}
