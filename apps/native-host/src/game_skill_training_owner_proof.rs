use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::io::{Read, Write};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap()
}
fn seed(
    sql: &mut Conn,
    account: &AccountRecord,
    rows: &Value,
    globals: &Value,
    revision: i64,
) -> Vec<CharacterRecord> {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    let rows: Vec<CharacterRecord> = serde_json::from_value(rows.clone()).unwrap();
    for (ordinal, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",
            params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>globals.to_string()},
    )
    .unwrap();
    rows
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn drain_to_idle(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames.push(frame(stream).unwrap());
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(frame) => frames.push(frame),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(err) => panic!("unexpected TCP closure: {err}"),
        }
        assert!(frames.len() < 1000);
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}

fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &AccountRecord,
    mac: &str,
    now: u64,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":"training-test-only","mac":mac})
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
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 0 && opcode(f) == 2)
    );
    request(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq)
}

#[test]
#[ignore = "actual C# C29 retired and live owner proof, real native TCP and MySQL; GitHub Actions only"]
fn actual_csharp_training_retired_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_TRAINING_RETIRED_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_TRAINING_RETIRED_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_training_retired_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = connect(&database, &password);
    let seeded = seed(
        &mut sql,
        &account,
        &source["BeforeRows"],
        &source["BeforeGlobals"],
        source["BeforeRevision"].as_i64().unwrap(),
    );
    let id = seeded[0].id;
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
    let (mut old, mut old_seq) = join(
        addr,
        store.clone(),
        pending.clone(),
        &account,
        "aabbccddee77",
        now,
    );
    // Source normally rejects duplicate live selections. Stage exactly the
    // retired registry identity in test-only state, leaving the old socket
    // and Selected intact. The replacement C4 and C29 requests are real TCP.
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert_eq!(
            game.test_services.online.lock().unwrap().remove(&id),
            Some(1)
        );
    }
    let (mut new, mut new_seq) = join(addr, store.clone(), pending, &account, "aabbccddee78", now);
    assert_eq!(game.test_services.online.lock().unwrap().get(&id), Some(&2));
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let active = case["Name"] == "active-learn";
        let before = store.account_snapshot(&account.id).unwrap();
        let (stream, seq) = if active {
            (&mut new, &mut new_seq)
        } else {
            (&mut old, &mut old_seq)
        };
        request(stream, seq, 29, &decode(&case["Body"]));
        let frames = drain_to_idle(stream);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len(), "{}", case["Name"]);
        for (f, e) in frames.iter().zip(expected) {
            let e = decode(e);
            assert_eq!(&f[..3], &e[..3]);
            assert_eq!(&f[16..], &e[16..]);
        }
        let after = store.account_snapshot(&account.id).unwrap();
        if active {
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(after.characters[1], before.characters[1]);
            let expected = row(&case["SelectedAfter"]).state().unwrap();
            let got = after.characters[0].state().unwrap();
            for field in ["skills", "sp_spent", "title_actions", "skill_commands"] {
                assert_eq!(got[field], expected[field]);
            }
        } else {
            assert_eq!(after.revision, before.revision);
            assert_eq!(after.globals, before.globals);
            assert_eq!(after.characters, before.characters);
        }
    }
    drop(old);
    drop(new);
    game.stop();
    println!(
        "NATIVE_SKILL_TRAINING_RETIRED_PASS cases=3 retired=2 active=1 ordered=C29,N19 actual-tcp=true"
    );
}
