//! Real authenticated C251 with synthetic roles and actual local scene peers.
use super::game_weekly_roster_proof::{barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::sync::atomic::AtomicI64;
struct Clock {
    wall: u64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.wall)
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn body(item: u32, slot: u16) -> Vec<u8> {
    let mut body = item.to_le_bytes().to_vec();
    body.extend(slot.to_le_bytes());
    body
}
fn use_effect(
    stream: &mut TcpStream,
    seq: &mut u16,
    body: &[u8],
    actor: u16,
    success: bool,
    feedback: bool,
) {
    request(stream, seq, 251, body);
    let frames = barrier(stream, seq);
    let ack = frames.iter().position(|f| f[..3] == [1, 251, 0]).unwrap();
    let display: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[..3] == [0, 219, 0])
        .collect();
    let diffs: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[..3] == [0, 14, 0])
        .collect();
    let messages: Vec<_> = frames.iter().filter(|f| f[..3] == [0, 232, 1]).collect();
    if success {
        assert_eq!(&frames[ack][16..], &[1, body[4], body[5], 0]);
        assert_eq!(display.len(), 1);
        assert_eq!(diffs.len(), 1);
        assert!(ack < display[0].0 && display[0].0 < diffs[0].0);
        assert_eq!(
            &display[0].1[16..],
            &[&actor.to_le_bytes()[..], &body[..4], &[0]].concat()
        );
    } else {
        assert_eq!(&frames[ack][16..], &[0, 22, 0]);
        assert!(display.is_empty() && diffs.is_empty());
    }
    assert_eq!(messages.len(), if feedback { 2 } else { 0 });
}
fn move_area(stream: &mut TcpStream, seq: &mut u16, area: u8, x: u16, y: u16) {
    let mut body = vec![0; 20];
    body[..4].copy_from_slice(&38u32.to_le_bytes());
    body[4] = area;
    body[5..7].copy_from_slice(&x.to_le_bytes());
    body[7..9].copy_from_slice(&y.to_le_bytes());
    body[9] = 5;
    request(stream, seq, 36, &body);
    let _ = barrier(stream, seq);
}
fn peer_effect(stream: &mut TcpStream, seq: &mut u16, actor: u16, item: u32, count: usize) {
    let frames = barrier(stream, seq);
    let effects: Vec<_> = frames.iter().filter(|f| f[..3] == [0, 219, 0]).collect();
    assert_eq!(effects.len(), count);
    for effect in effects {
        assert_eq!(
            &effect[16..],
            &[&actor.to_le_bytes()[..], &item.to_le_bytes(), &[0]].concat()
        )
    }
}
#[test]
#[ignore = "normal authenticated synthetic role and viewer, isolated MySQL only"]
fn native_town_effect_tcp() {
    let db = std::env::var("RUST_TOWN_EFFECT_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_town_effect_tcp_rust_")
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
    let mut actor = store
        .create_character(owner, &name("EffectA"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let peer = store
        .create_character(owner, &name("EffectB"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = actor.state().unwrap();
    state["inventory"] = json!([
        [65, 10002625, 3],
        [67, 2680401, 2],
        [68, 7576, 1],
        [69, 490009180, 1]
    ]);
    state["inventory_locks"] = json!({"68":false});
    actor.state_json = state.to_string();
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
        params! {"raw"=>serde_json::to_string(&actor).unwrap(),"id"=>actor.id},
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let clock = Arc::new(Clock {
        wall: now,
        tick: AtomicI64::new(10000),
    });
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20195,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccdedd01", now);
    let (mut viewer, mut viewer_seq) =
        join(addr, store.clone(), pending.clone(), "aabbccdedd02", now);
    let effect = 10002625u32;
    use_effect(
        &mut stream,
        &mut seq,
        &body(effect, 65),
        actor.id,
        false,
        false,
    );
    for (socket, seq, idx) in [
        (&mut stream, &mut seq, 0),
        (&mut viewer, &mut viewer_seq, 1),
    ] {
        request(socket, seq, 4, &[idx, 0]);
        assert!(
            barrier(socket, seq)
                .iter()
                .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
        );
    }
    use_effect(
        &mut stream,
        &mut seq,
        &body(effect, 65),
        actor.id,
        true,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, effect, 0);
    let state = store.account_snapshot(owner).unwrap();
    let visible = state
        .characters
        .iter()
        .find(|r| r.id == actor.id)
        .unwrap()
        .state()
        .unwrap();
    assert_eq!(visible["inventory"][0], json!([65, effect, 2]));
    clock.tick.fetch_add(100, Ordering::SeqCst);
    move_area(&mut stream, &mut seq, 0, 622, 196);
    use_effect(
        &mut stream,
        &mut seq,
        &body(effect, 65),
        actor.id,
        true,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, effect, 0);
    move_area(&mut viewer, &mut viewer_seq, 0, 630, 200);
    let _ = barrier(&mut stream, &mut seq);
    let _ = barrier(&mut viewer, &mut viewer_seq);
    clock.tick.fetch_add(100, Ordering::SeqCst);
    use_effect(
        &mut stream,
        &mut seq,
        &body(effect, 65),
        actor.id,
        true,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, effect, 1);
    use_effect(
        &mut stream,
        &mut seq,
        &body(effect, 65),
        actor.id,
        false,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, effect, 0);
    use_effect(
        &mut stream,
        &mut seq,
        &body(7576, 68),
        actor.id,
        false,
        true,
    );
    use_effect(
        &mut stream,
        &mut seq,
        &body(490009180, 69),
        actor.id,
        false,
        true,
    );
    use_effect(&mut stream, &mut seq, &[1], actor.id, false, false);
    let before = store.account_snapshot(owner).unwrap();
    sql.query_drop("CREATE TRIGGER town_effect_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback'").unwrap();
    use_effect(
        &mut stream,
        &mut seq,
        &body(2680401, 67),
        actor.id,
        false,
        true,
    );
    assert_eq!(
        before.characters,
        store.account_snapshot(owner).unwrap().characters
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, 2680401, 0);
    sql.query_drop("DROP TRIGGER town_effect_tcp_fault")
        .unwrap();
    use_effect(
        &mut stream,
        &mut seq,
        &body(2680401, 67),
        actor.id,
        true,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, 2680401, 1);
    let first = store.account_snapshot(owner).unwrap();
    use_effect(
        &mut stream,
        &mut seq,
        &body(2680401, 67),
        actor.id,
        false,
        false,
    );
    assert_eq!(
        first.characters,
        store.account_snapshot(owner).unwrap().characters
    );
    move_area(&mut viewer, &mut viewer_seq, 1, 450, 234);
    let _ = barrier(&mut stream, &mut seq);
    let _ = barrier(&mut viewer, &mut viewer_seq);
    clock.tick.fetch_add(10000, Ordering::SeqCst);
    use_effect(
        &mut stream,
        &mut seq,
        &body(2680401, 67),
        actor.id,
        true,
        false,
    );
    peer_effect(&mut viewer, &mut viewer_seq, actor.id, 2680401, 0);
    let saved = store.account_snapshot(owner).unwrap();
    let active = saved.characters.iter().find(|r| r.id == actor.id).unwrap();
    assert_eq!(
        active.state().unwrap()["inventory"],
        json!([[68, 7576, 1], [69, 490009180, 1]])
    );
    assert_eq!(
        saved
            .characters
            .iter()
            .find(|r| r.id == peer.id)
            .unwrap()
            .state()
            .unwrap()["inventory"],
        first
            .characters
            .iter()
            .find(|r| r.id == peer.id)
            .unwrap()
            .state()
            .unwrap()["inventory"]
    );
    drop(stream);
    drop(viewer);
    game.stop();
    let reopened = NativeMysqlStore::open(config()).unwrap();
    let persisted = reopened.account_snapshot(owner).unwrap();
    assert_eq!(
        persisted
            .characters
            .iter()
            .find(|r| r.id == actor.id)
            .unwrap()
            .state()
            .unwrap()["inventory"],
        active.state().unwrap()["inventory"]
    );
    println!(
        "NATIVE_TOWN_EFFECT_TCP_PASS authenticated=true rollback=true cooldown=true private-excluded=true public-peer=true reward-item-preserved=true reopen=true"
    );
}
