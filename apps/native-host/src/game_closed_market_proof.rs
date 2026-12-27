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
                &json!({"account":"market_closed","password":"economy-test-only","mac":mac})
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
fn select(stream: &mut TcpStream, seq: &mut u16) {
    request(stream, seq, 4, &[0, 0]);
    let frames = barrier(stream, seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    let advertised: Vec<_> = frames
        .iter()
        .filter(|f| f[..3] == [0, 183, 0])
        .map(|f| f[16..].to_vec())
        .collect();
    assert_eq!(advertised, [vec![0, 0], vec![1, 0]]);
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
) -> usize {
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Phase"] == phase)
        .collect();
    assert_eq!(cases.len(), 70);
    let before = raw_snapshot(sql);
    for case in &cases {
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&case["Body"]);
        request(stream, seq, op, &body);
        let actual = barrier(stream, seq);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{phase} C{op}");
        assert_eq!(actual.len(), 1);
        let exp = decode(&expected[0]);
        assert_eq!(&actual[0][..7], &exp[..7]);
        assert_eq!(&actual[0][13..], &exp[13..]);
        assert_eq!(
            raw_snapshot(sql),
            before,
            "{phase} C{op} raw physical state"
        );
    }
    cases.len()
}
#[test]
#[ignore = "actual source and native TCP closed market against isolated MySQL; Actions only"]
fn actual_csharp_closed_market_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CLOSED_MARKET_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Faults"], 10);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 350);
    let dungeon: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Phase"] == "Dungeon")
        .collect();
    assert_eq!(dungeon.len(), 70);
    for case in dungeon {
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let expected = decode(&case["Frames"][0]);
        let mut sends = 0;
        crate::closed_market::publish(op, &decode(&case["Body"]), |body| {
            assert_eq!(body, &expected[16..]);
            sends += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(sends, 1);
    }
    let enabled = decode(&source["Enabled"][0]);
    assert_eq!(enabled[16], 1);
    assert_eq!(enabled.len(), 74);
    let db = std::env::var("RUST_CLOSED_MARKET_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_closed_market_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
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
    let account: AccountRecord = serde_json::from_value(initial["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>initial["Account"].to_string()},
    )
    .unwrap();
    let rows: Vec<_> = initial["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(row)
        .collect();
    let role = &rows[0];
    for (ordinal, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',:rev,:raw)",params!{"rev"=>initial["DocRevision"].as_i64().unwrap(),"raw"=>initial["DocRaw"].as_str().unwrap()}).unwrap();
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
    let mut preauth = TcpStream::connect(addr).unwrap();
    preauth
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut preauth);
    let mut preauth_seq = 0;
    let mut count = check_cases(&mut preauth, &mut preauth_seq, &source, "PreAuth", &mut sql);
    drop(preauth);
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee81", now);
    count += check_cases(&mut old, &mut old_seq, &source, "Roster", &mut sql);
    select(&mut old, &mut old_seq);
    count += check_cases(&mut old, &mut old_seq, &source, "Town", &mut sql);
    let old_peer = {
        let _gate = game.test_services.command_gate.lock().unwrap();
        game.test_services
            .online
            .lock()
            .unwrap()
            .remove(&role.id)
            .unwrap()
    };
    let (mut active, mut active_seq) = join(addr, store.clone(), pending, "aabbccddee82", now);
    select(&mut active, &mut active_seq);
    assert_ne!(
        game.test_services.online.lock().unwrap().get(&role.id),
        Some(&old_peer)
    );
    count += check_cases(&mut old, &mut old_seq, &source, "Retired", &mut sql);
    count += check_cases(&mut active, &mut active_seq, &source, "Town", &mut sql);
    request(&mut old, &mut old_seq, 7, &[]);
    barrier(&mut old, &mut old_seq);
    count += check_cases(&mut old, &mut old_seq, &source, "Roster", &mut sql);
    assert_eq!(count, 420);
    // A closed-market handler never needs to load/write an auction document.
    // Its raw source listing and mail survive a real reselect and repeat.
    let raw: String = sql
        .query_first("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'")
        .unwrap()
        .unwrap();
    let expected: Value = serde_json::from_str(initial["DocRaw"].as_str().unwrap()).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap()["Listings"],
        expected["Listings"]
    );
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap()["Mails"],
        expected["Mails"]
    );
    drop(old);
    drop(active);
    game.stop();
    println!("NATIVE_CLOSED_MARKET_TCP_PASS cases={count}");
}
