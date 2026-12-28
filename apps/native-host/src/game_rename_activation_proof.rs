//! Owned-ticket activation and later name change through the existing normal
//! authentication loopback fixture. No external account or purchase path.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
fn exchange(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
    barrier(stream, seq)
}
fn activation(stream: &mut TcpStream, seq: &mut u16, body: &[u8]) -> (bool, usize) {
    let frames = exchange(stream, seq, 501, body);
    let tag = 501u16.to_le_bytes();
    let replies: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 1 && f[1..3] == tag)
        .collect();
    assert_eq!(replies.len(), 1);
    let (ack, reply) = replies[0];
    let diffs: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[..3] == [0, 14, 0])
        .collect();
    match &reply[16..] {
        [1] => {
            assert!(diffs.iter().all(|(index, _)| *index < ack));
            (true, diffs.len())
        }
        [0, 20, 0] => {
            assert!(diffs.is_empty());
            (false, 0)
        }
        other => panic!("unexpected activation response {other:?}"),
    }
}
fn rename_body(old: &str, new: &str) -> Vec<u8> {
    let mut body = vec![0];
    for name in [old, new] {
        body.extend((name.len() as u32).to_le_bytes());
        body.extend(name.as_bytes());
    }
    body.push(1);
    body
}
#[test]
#[ignore = "normal login and actual native C501/C135 with own synthetic role, isolated MySQL only"]
fn native_rename_activation_tcp() {
    let db = std::env::var("RUST_RENAME_ACTIVATION_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_rename_activation_tcp_rust_")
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
        .create_character(owner, &name("RenameA"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let sibling = store
        .create_character(owner, &name("RenameB"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = row.state().unwrap();
    state["inventory"] = json!([[65, 2660698, 2], [66, 2660698, 1], [67, 8474, 1]]);
    state["inventory_locks"] = json!({"66":false});
    state["tutorial_finished"] = json!(true);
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
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddea01", now);
    let ticket = [65, 0];
    assert_eq!(activation(&mut stream, &mut seq, &ticket), (false, 0));
    let entered = exchange(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(entered.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    let before = store.account_snapshot(owner).unwrap();
    let original = before
        .characters
        .iter()
        .find(|r| r.id == row.id)
        .unwrap()
        .clone();
    for body in [&[65][..], &[65, 0, 1], &[66, 0], &[67, 0], &[68, 0]] {
        assert_eq!(activation(&mut stream, &mut seq, body), (false, 0));
    }
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        before.characters
    );
    sql.query_drop("CREATE TRIGGER rename_activation_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rename activation failure'").unwrap();
    assert_eq!(activation(&mut stream, &mut seq, &ticket), (false, 0));
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        before.characters
    );
    sql.query_drop("DROP TRIGGER rename_activation_tcp_fault")
        .unwrap();
    assert_eq!(activation(&mut stream, &mut seq, &ticket), (true, 1));
    let activated = store.account_snapshot(owner).unwrap();
    let active = activated
        .characters
        .iter()
        .find(|r| r.id == row.id)
        .unwrap();
    let state = active.state().unwrap();
    assert_eq!(state["character_rename"]["Source"], 2660698);
    assert_eq!(state["character_rename"]["Granted"], seconds);
    assert_eq!(
        state["inventory"],
        json!([[65, 2660698, 1], [66, 2660698, 1], [67, 8474, 1]])
    );
    assert_eq!(state["cera"], original.state().unwrap()["cera"]);
    assert_eq!(
        activated.characters.iter().find(|r| r.id == sibling.id),
        before.characters.iter().find(|r| r.id == sibling.id)
    );
    assert_eq!(activation(&mut stream, &mut seq, &ticket), (false, 0));
    assert_eq!(
        store.account_snapshot(owner).unwrap().characters,
        activated.characters
    );
    let _ = exchange(&mut stream, &mut seq, 7, &[]);
    let renamed = exchange(
        &mut stream,
        &mut seq,
        135,
        &rename_body("RenameA", "RenamedA"),
    );
    assert!(renamed.iter().any(|f| f[..3] == [1, 135, 0] && f[16] == 1));
    let saved = store.account_snapshot(owner).unwrap();
    let role = saved.characters.iter().find(|r| r.id == row.id).unwrap();
    assert_eq!(role.name, "RenamedA");
    let state = role.state().unwrap();
    assert_eq!(state["character_rename"]["Source"], 0);
    assert_eq!(
        state["character_rename"]["NextAllowed"],
        seconds + 90 * 86400
    );
    assert_eq!(
        state["inventory"],
        json!([[65, 2660698, 1], [66, 2660698, 1], [67, 8474, 1]])
    );
    drop(stream);
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let (mut stream, mut seq) = join(addr, reopened.clone(), pending, "aabbccddea02", now);
    let entered = exchange(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(entered.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    assert_eq!(activation(&mut stream, &mut seq, &ticket), (false, 0));
    let reloaded = reopened.account_snapshot(owner).unwrap();
    let persisted = reloaded.characters.iter().find(|r| r.id == row.id).unwrap();
    assert_eq!(persisted.name, "RenamedA");
    assert_eq!(persisted.state().unwrap()["inventory"], state["inventory"]);
    assert_eq!(
        persisted.state().unwrap()["character_rename"],
        state["character_rename"]
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_RENAME_ACTIVATION_TCP_PASS authenticated=true locked=true paid-once=true rollback=true rename-consumed=true cooldown=true relogin=true"
    );
}
