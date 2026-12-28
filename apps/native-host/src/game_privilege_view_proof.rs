//! Existing source privilege contract roster-only view; no selected service.
use super::game_weekly_roster_proof::{barrier, request};
use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::{AtomicI64, AtomicU64};
struct Clock {
    wall: AtomicU64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.wall.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn seed(sql: &mut Conn, snapshot: &Value) {
    for (ordinal, raw) in snapshot["Accounts"].as_array().unwrap().iter().enumerate() {
        let row: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>row.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>snapshot["Revision"].as_i64().unwrap(),"globals"=>snapshot["Globals"].to_string()}).unwrap();
    for document in snapshot["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
}
fn join_account(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &str,
    mac: &str,
    now: u64,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":account,"password":"economy-test-only","mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut head = [0u8; 16];
    stream.read_exact(&mut head).unwrap();
    let n = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&n));
    stream.read_exact(&mut vec![0; n - 16]).unwrap();
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    let frames = barrier(&mut stream, &mut seq);
    assert!(frames.iter().any(|p| p[..3] == [0, 2, 0]));
    (stream, seq, frames)
}

fn physical(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|q|sql.query(q).unwrap()).collect()
}
fn tag(frame: &[u8]) -> (u8, u16) {
    (frame[0], u16::from_le_bytes([frame[1], frame[2]]))
}
fn visibility(frames: &[Vec<u8>]) -> (Vec<u16>, u8) {
    let frame = frames.iter().find(|f| tag(f) == (0, 108)).unwrap();
    assert_eq!(frame[15], 1);
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&frame[16..])
        .read_to_end(&mut raw)
        .unwrap();
    let count = u16::from_le_bytes(raw[..2].try_into().unwrap()) as usize;
    let extras = raw[2 + count * 15];
    assert_eq!(raw.len(), 3 + count * 15 + usize::from(extras) * 50);
    (
        raw[2..2 + count * 15]
            .chunks_exact(15)
            .map(|r| u16::from_le_bytes([r[0], r[1]]))
            .collect(),
        extras,
    )
}
fn inactive(frames: &[Vec<u8>]) {
    let got = frames.iter().find(|f| tag(f) == (0, 1631)).unwrap();
    assert_eq!(&got[16..], &crate::privilege_view::body(None));
    assert_eq!(visibility(frames), (vec![414, 462, 482, 2449], 0));
}
#[test]
#[ignore = "actual source and native normal authenticated local roster only"]
fn native_privilege_view_tcp() {
    let db = std::env::var("RUST_PRIVILEGE_VIEW_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_privilege_view_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_PRIVILEGE_VIEW_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    let now = cases[0]["Now"].as_u64().unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    let path = std::env::temp_dir().join(format!("{db}-activities.json"));
    std::fs::write(&path, cases[0]["Config"].to_string()).unwrap();
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let clock = Arc::new(Clock {
        wall: AtomicU64::new(now),
        tick: AtomicI64::new(1000),
    });
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20198,
            roster_slots: 50,
        },
        clock.clone(),
        Some(path.clone()),
    )
    .unwrap();
    let initial = physical(&mut sql);
    let mut admitted = 0;
    let mut denied = 0;
    for (i, case) in cases.iter().enumerate() {
        let label = case["Label"].as_str().unwrap();
        let now = case["Now"].as_u64().unwrap();
        clock.wall.store(now, Ordering::SeqCst);
        clock.tick.fetch_add(10, Ordering::SeqCst);
        std::fs::write(&path, case["Config"].to_string()).unwrap();
        let (mut stream, mut seq, frames) = join_account(
            addr,
            store.clone(),
            pending.clone(),
            case["Account"].as_str().unwrap(),
            &format!("aabbccddfe{:02x}", i + 1),
            now,
        );
        let want: Vec<_> = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| STANDARD.decode(s.as_str().unwrap()).unwrap())
            .collect();
        let got = frames.iter().find(|f| tag(f) == (0, 1631)).unwrap();
        let source1631 = want.iter().find(|f| tag(f) == (0, 1631)).unwrap();
        let active = case["Admitted"].as_bool().unwrap();
        if active {
            admitted += 1;
            assert_eq!(
                &got[..7],
                &source1631[..7],
                "{label}: exact roster receipt header"
            );
            assert_eq!(
                &got[13..],
                &source1631[13..],
                "{label}: exact live owned receipt"
            );
            // The actual source event is present; do NOT copy the source's
            // optional rental-availability parameter. That action is unsupported
            // and deliberately remains disabled in this read-only roster.
            assert_eq!(
                visibility(&frames).0,
                visibility(&want).0,
                "{label}: actual source visible event"
            );
            assert_eq!(
                visibility(&frames).1,
                0,
                "{label}: no unsupported rental flag"
            );
        } else {
            denied += 1;
            inactive(&frames);
            if !case["SourceLive"].as_bool().unwrap() {
                assert_eq!(
                    &got[13..],
                    &source1631[13..],
                    "{label}: exact source inactive receipt"
                );
            }
        }
        assert_eq!(
            physical(&mut sql),
            initial,
            "{label}: roster changed durable data"
        );
        if label == "valid" {
            let mut purchase = vec![0; 19];
            purchase[2] = 1;
            purchase[7..11].copy_from_slice(&9_002_484u32.to_le_bytes());
            for (op, body) in [
                (1632, vec![0; 21]),
                (1633, vec![0; 22]),
                (1769, vec![0; 15]),
                (64, purchase),
            ] {
                request(&mut stream, &mut seq, op, &body);
                let response = barrier(&mut stream, &mut seq);
                let receipt = response.iter().find(|f| tag(f) == (1, op)).unwrap();
                assert_eq!(&receipt[16..], crate::privilege_view::denial(op).unwrap());
                assert_eq!(
                    physical(&mut sql),
                    initial,
                    "closed service {op} mutated data"
                );
            }
        }
        request(&mut stream, &mut seq, 3, &[0]);
    }
    assert_eq!((admitted, denied), (2, 7));
    // Rollback or malformed operator configuration must not reopen a
    // previously observed owner contract. Restore the last accepted revision.
    let now = cases.last().unwrap()["Now"].as_u64().unwrap();
    for (i, raw) in [cases[0]["Config"].to_string(), "{invalid".to_string()]
        .into_iter()
        .enumerate()
    {
        std::fs::write(&path, raw).unwrap();
        let (mut stream, mut seq, frames) = join_account(
            addr,
            store.clone(),
            pending.clone(),
            "priv_valid",
            &format!("aabbccddfd{:02x}", i + 1),
            now,
        );
        inactive(&frames);
        request(&mut stream, &mut seq, 3, &[0]);
    }
    std::fs::write(&path, cases.last().unwrap()["Config"].to_string()).unwrap();
    // The shared auction cache still knows its prior live snapshot, but a
    // durable pending/unknown contract must suppress the new roster view.
    let doc = source["Initial"]["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Key"] == "auction-mailbox")
        .unwrap();
    let mut pending_doc = doc["Payload"].clone();
    pending_doc["Pending"] = serde_json::json!({"Unknown":true});
    sql.exec_drop(
        "UPDATE cn100_documents SET payload=:payload WHERE document_key='auction-mailbox'",
        params! {"payload"=>pending_doc.to_string()},
    )
    .unwrap();
    let (mut stream, mut seq, frames) = join_account(
        addr,
        store.clone(),
        pending.clone(),
        "priv_valid",
        "aabbccddfd03",
        now,
    );
    inactive(&frames);
    request(&mut stream, &mut seq, 3, &[0]);
    sql.exec_drop(
        "UPDATE cn100_documents SET payload=:payload WHERE document_key='auction-mailbox'",
        params! {"payload"=>doc["Payload"].to_string()},
    )
    .unwrap();
    assert_eq!(physical(&mut sql), initial);
    game.stop();
    std::fs::remove_file(path).unwrap();
    println!(
        "NATIVE_PRIVILEGE_VIEW_PASS source=9 live=2 inactive=7 closed-actions=4 stale-config=true pending-fails-closed=true authenticated=true readonly=true"
    );
}
