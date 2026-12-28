#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    quest_complete,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};
#[path = "support/entry_frame.rs"]
mod entry_frame;

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn same(actual: CharacterRecord, mut expected: CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, expected);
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
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> CharacterRecord {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let character = row(&case["PhysicalBefore"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn compare(packets: &[EntryPacket], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(packets.len(), expected.len(), "{label}");
    for (p, e) in packets.iter().zip(expected) {
        let e = decode(e);
        let actual = encode_native_server_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            u16::from_le_bytes(e[11..13].try_into().unwrap()),
            &p.body,
            p.compressed,
        )
        .unwrap();
        entry_frame::compare_entry_frame(actual, e, label);
    }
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
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut frames = vec![frame(stream).unwrap()];
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(f) => frames.push(f),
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

#[test]
#[ignore = "actual pinned CSharp C34, MySQL fault and physical row checks, and native TCP; Actions only"]
fn actual_csharp_quest_complete_sql_and_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_QUEST_COMPLETE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 33);
    let database = std::env::var("RUST_QUEST_COMPLETE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quest_complete_rust_")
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
    let mut changes = 0;
    let mut failures = Vec::new();
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        eprintln!("case {label}");
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let before = seed(&mut sql, &account, case);
            let selected =
                (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
            let fault = case["Fault"].as_bool().unwrap();
            if fault {
                sql.query_drop("CREATE TRIGGER quest_complete_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust quest complete save failed'").unwrap();
            }
            let now = case["Now"].as_i64().unwrap();
            let result = quest_complete::execute(
                &store,
                selected.as_ref(),
                Some(&account.id),
                case["Current"].as_bool().unwrap(),
                case["Phase"].as_str().unwrap(),
                &decode(&case["Body"]),
                now,
            )
            .unwrap();
            if fault {
                sql.query_drop("DROP TRIGGER quest_complete_fault").unwrap();
            }
            let snapshot = store.account_snapshot(&account.id).unwrap();
            assert_eq!(
                snapshot.revision,
                case["AfterRevision"].as_i64().unwrap(),
                "{label}"
            );
            assert_eq!(snapshot.globals, case["AfterGlobals"], "{label}");
            let physical = snapshot.characters[0].clone();
            same(physical.clone(), row(&case["PhysicalAfter"]));
            let packets = if let Some(saved) = result.saved {
                changes += 1;
                same(saved.character.clone(), row(&case["SelectedAfter"]));
                quest_complete::packets(
                    &before,
                    &saved.snapshot,
                    &saved.character,
                    result.quest,
                    result.exp,
                    now,
                )
                .unwrap()
            } else {
                assert_eq!(physical, before, "raw no-op/rejected state {label}");
                quest_complete::failure_packets(&result).unwrap()
            };
            compare(&packets, &case["Frames"], label);
        }));
        if checked.is_err() {
            failures.push(label);
        }
    }
    assert!(failures.is_empty(), "parity mismatches: {failures:?}");
    assert!(changes >= 12);
    // A real C34 packet must reach the same transaction from the production
    // session, and retry must observe the task already completed.
    let initial = &cases[0];
    seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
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
        &[&[0u8; 8][..], b"aabbccddee77"].concat(),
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
            .any(|f| opcode(f) == 4 && f[0] == 1 && f[16] == 1)
    );
    request(&mut stream, &mut seq, 34, &decode(&initial["Body"]));
    let frames = drain_to_idle(&mut stream);
    let opcodes = frames.iter().map(|f| (f[0], opcode(f))).collect::<Vec<_>>();
    assert_eq!(
        opcodes,
        vec![(0, 14), (0, 37), (1, 34), (0, 561), (0, 342), (0, 21)]
    );
    let selected = store.characters(&account.id).unwrap().remove(0);
    let state = selected.state().unwrap();
    assert_eq!(state["accepted_quests"], json!([]));
    assert_eq!(state["completed_quests"], json!([3145, 4873]));
    let expected = row(&initial["PhysicalAfter"]);
    assert_eq!(state["gold"], expected.state().unwrap()["gold"]);
    assert_eq!(state["exp"], expected.state().unwrap()["exp"]);
    for (actual, reference) in frames.iter().zip(initial["Frames"].as_array().unwrap()) {
        if opcode(actual) != 342 {
            assert_eq!(&actual[16..], &decode(reference)[16..]);
        }
    }
    request(&mut stream, &mut seq, 34, &decode(&initial["Body"]));
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    assert_eq!(store.characters(&account.id).unwrap().remove(0), selected);
    drop(stream);
    game.stop();
    let reopened = Arc::new(
        NativeMysqlStore::open(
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
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(reopened.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee78"})
            )
            .unwrap(),
            now + 1000
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        reopened.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now + 1000)),
    )
    .unwrap();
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
        &[&[0u8; 8][..], b"aabbccddee78"].concat(),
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
    let saved = reopened.characters(&account.id).unwrap().remove(0);
    assert_eq!(
        saved.state().unwrap()["completed_quests"],
        json!([3145, 4873])
    );
    request(&mut stream, &mut seq, 34, &decode(&initial["Body"]));
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    assert_eq!(reopened.characters(&account.id).unwrap().remove(0), saved);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_QUEST_COMPLETE_SOURCE_PASS cases={} saves={changes} handler=C34 native-tcp=true retry=true relogin=true",
        cases.len()
    );
}
