use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::{Read, Write};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 0 {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
fn request(stream: &mut TcpStream, sequence: &mut u16, op: u16, body: &[u8]) {
    let mut bytes = vec![0; 13 + body.len()];
    bytes[0] = 1;
    bytes[1..3].copy_from_slice(&op.to_le_bytes());
    bytes[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    bytes[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    bytes[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&bytes).unwrap();
}
fn barrier(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
    request(stream, seq, 637, &[]);
    let mut out = Vec::new();
    for _ in 0..400 {
        let packet = frame(stream);
        if packet[..3] == [1, 125, 2] {
            return out;
        }
        out.push(packet);
    }
    panic!("missing TCP barrier")
}
fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    mac: &str,
    now: u64,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"return_title_query","password":"economy-test-only","mac":mac})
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
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut stream);
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|f| f[..3] == [0, 2, 0])
    );
    (stream, seq)
}
fn select(stream: &mut TcpStream, seq: &mut u16, index: u8) {
    request(stream, seq, 4, &[index, 0]);
    let frames = barrier(stream, seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
}
fn raw_snapshot(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|query| sql.query(query).unwrap()).collect()
}
fn check_cases(
    stream: &mut TcpStream,
    seq: &mut u16,
    source: &Value,
    phase: &str,
    sql: &mut Conn,
) -> (usize, usize) {
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Phase"] == phase)
        .collect();
    assert_eq!(cases.len(), 20);
    let before = raw_snapshot(sql);
    let mut good = 0;
    for case in &cases {
        let body = decode(&case["Body"]);
        request(stream, seq, 409, &body);
        let actual = barrier(stream, seq);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{phase} C409 frame count");
        assert_eq!(actual.len(), 1);
        let exp = decode(&expected[0]);
        assert_eq!(&actual[0][..7], &exp[..7], "{phase} C409 frame header");
        assert_eq!(&actual[0][13..], &exp[13..], "{phase} C409 complete body");
        good += usize::from(actual[0][16] == 1);
        assert_eq!(raw_snapshot(sql), before, "{phase} C409 no physical write");
    }
    (cases.len(), good)
}
#[test]
#[ignore = "actual source and native C409 read-only title query, isolated MySQL, Actions only"]
fn actual_csharp_title_return_query_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("RETURN_TITLE_QUERY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Cases"].as_array().unwrap().len(), 240);
    assert_eq!(source["Good"], 12);
    assert_eq!(source["Faults"], 3);
    let direct = source["Direct"].as_array().unwrap();
    assert_eq!(direct.len(), 8);
    for c in direct {
        let row = row(&c["Selected"]);
        let body = decode(&c["Body"]);
        let expected = decode(&c["Frames"][0]);
        assert_eq!(
            crate::title_return_query::response(Some(&row), true, "Town", &body).unwrap(),
            &expected[16..],
            "{:?}",
            c["Name"]
        );
    }
    let db = std::env::var("RUST_RETURN_TITLE_QUERY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_return_title_query_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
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
            .db_name(Some(db))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &source["Initial"];
    for (ordinal, a) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_value(a.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>a.to_string()}).unwrap();
    }
    let rows: Vec<_> = initial["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(row)
        .collect();
    assert_eq!(rows.len(), 4);
    for (ordinal, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    let now = source["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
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
    let mut count = 0;
    let mut good = 0;
    let mut run = |w: &mut TcpStream, seq: &mut u16, phase: &str, sql: &mut Conn| {
        let (n, y) = check_cases(w, seq, &source, phase, sql);
        count += n;
        good += y;
    };
    let mut preauth = TcpStream::connect(addr).unwrap();
    preauth
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut preauth);
    let mut preauth_seq = 0;
    run(&mut preauth, &mut preauth_seq, "PreAuth", &mut sql);
    drop(preauth);
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee51", now);
    run(&mut old, &mut old_seq, "Roster", &mut sql);
    select(&mut old, &mut old_seq, 0);
    run(&mut old, &mut old_seq, "TownMissing", &mut sql);
    sql.query_drop("CREATE TRIGGER return_title_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C409'").unwrap();
    run(&mut old, &mut old_seq, "TownWriteBlocked", &mut sql);
    sql.query_drop("DROP TRIGGER return_title_no_world_write")
        .unwrap();
    for (index, phase) in [
        (1, "TownRecorded"),
        (2, "TownCompleted"),
        (3, "TownLowLevel"),
    ] {
        request(&mut old, &mut old_seq, 7, &[]);
        barrier(&mut old, &mut old_seq);
        select(&mut old, &mut old_seq, index);
        run(&mut old, &mut old_seq, phase, &mut sql);
    }
    request(&mut old, &mut old_seq, 7, &[]);
    barrier(&mut old, &mut old_seq);
    run(&mut old, &mut old_seq, "AfterC7", &mut sql);
    select(&mut old, &mut old_seq, 0);
    run(&mut old, &mut old_seq, "TownRelog", &mut sql);
    let old_peer = {
        let _gate = game.test_services.command_gate.lock().unwrap();
        game.test_services
            .online
            .lock()
            .unwrap()
            .remove(&rows[0].id)
            .unwrap()
    };
    let (mut active, mut active_seq) = join(addr, store.clone(), pending, "aabbccddee52", now);
    select(&mut active, &mut active_seq, 0);
    assert_ne!(
        game.test_services.online.lock().unwrap().get(&rows[0].id),
        Some(&old_peer)
    );
    run(&mut old, &mut old_seq, "Retired", &mut sql);
    run(&mut active, &mut active_seq, "Replacement", &mut sql);
    for (op, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        request(&mut active, &mut active_seq, op, body);
        barrier(&mut active, &mut active_seq);
    }
    request(&mut active, &mut active_seq, 16, &[3, 0, 0, 0, 0]);
    let entered = barrier(&mut active, &mut active_seq);
    assert!(
        entered.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1),
        "actual dungeon C16"
    );
    request(&mut active, &mut active_seq, 37, &[]);
    let loaded = barrier(&mut active, &mut active_seq);
    let load_ack = loaded
        .iter()
        .find(|f| f[..3] == [1, 37, 0])
        .expect("actual dungeon C37");
    let expected = decode(&source["DungeonLoadAck"]);
    assert_eq!(&load_ack[..7], &expected[..7]);
    assert_eq!(&load_ack[13..], &expected[13..]);
    run(&mut active, &mut active_seq, "Dungeon", &mut sql);
    assert_eq!((count, good), (240, 12));
    // Production query sends exactly one packet; a source send failure was
    // captured for these same bodies. Inject a failed write at that same Rust
    // publish boundary, without changing production transport or persistence.
    let before = raw_snapshot(&mut sql);
    for body in [
        &[0x8b, 0x19, 0, 0, 1, 0, 0, 0, 0, 0][..],
        &[0x8b, 0x19, 0, 0, 2, 0, 0, 0, 0, 0][..],
        &[1][..],
    ] {
        let response =
            crate::title_return_query::response(Some(&rows[0]), true, "Town", body).unwrap();
        let mut attempts = 0;
        let err = crate::title_return_query::publish(&response, |_| {
            attempts += 1;
            Err(io::Error::other("isolated C409 send fault"))
        });
        assert!(err.is_err());
        assert_eq!(attempts, 1);
        assert_eq!(raw_snapshot(&mut sql), before);
    }
    drop(old);
    drop(active);
    game.stop();
    println!(
        "NATIVE_TITLE_RETURN_QUERY_PASS cases=240 good=12 direct=8 sendFaults=3 dungeon=1 retired=1 writeBlocked=1"
    );
}
