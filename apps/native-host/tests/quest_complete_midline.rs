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
    collections::BTreeSet,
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
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> Vec<CharacterRecord> {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let rows: Vec<CharacterRecord> = serde_json::from_value(case["BeforeRows"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    for (i, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    rows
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

fn compare_tcp(frames: &[Vec<u8>], source: &Value) {
    let expected = source["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), expected.len());
    for (actual, expected) in frames.iter().zip(expected) {
        let reference = decode(expected);
        assert_eq!(&actual[..3], &reference[..3]);
        if opcode(actual) == 342 {
            let mut a = Vec::new();
            let mut b = Vec::new();
            flate2::read::ZlibDecoder::new(&actual[16..])
                .read_to_end(&mut a)
                .unwrap();
            flate2::read::ZlibDecoder::new(&reference[16..])
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(a, b);
        } else {
            assert_eq!(&actual[16..], &reference[16..]);
        }
    }
}
fn compare_gameplay(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.level, expected.level);
    let actual = actual.state().unwrap();
    let expected = expected.state().unwrap();
    for key in [
        "accepted_quests",
        "completed_quests",
        "inventory",
        "exp",
        "gold",
        "skills",
        "sp_spent",
    ] {
        assert_eq!(actual[key], expected[key], "native chain {key}");
    }
}
#[test]
#[ignore = "actual pinned CSharp C34, MySQL fault and physical row checks, and native TCP; Actions only"]
fn actual_csharp_quest_midline_sql_and_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_QUEST_MIDLINE_JSON").unwrap()).unwrap(),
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
    assert_eq!(cases.len(), 1025);
    assert_eq!(source["CatalogIds"].as_array().unwrap().len(), 244);
    assert_eq!(source["CareerIds"].as_array().unwrap().len(), 24);
    assert_eq!(source["SelectableIds"].as_array().unwrap().len(), 0);
    assert_eq!(source["ItemRules"], 530);
    let database = std::env::var("RUST_QUEST_MIDLINE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quest_midline_rust_")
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
    let mut matrix = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        eprintln!("case {label}");
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let before = seed(&mut sql, &account, case);
            let selected = row(&case["SelectedBefore"]);
            let before_selected = before.iter().find(|r| r.id == selected.id).unwrap();
            let fault = case["Fault"].as_bool().unwrap();
            if fault {
                sql.query_drop("CREATE TRIGGER quest_complete_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust quest complete save failed'").unwrap();
            }
            let now = case["Now"].as_i64().unwrap();
            let result = quest_complete::execute(
                &store,
                Some(&selected),
                Some(&account.id),
                true,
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
            let references: Vec<CharacterRecord> =
                serde_json::from_value(case["AfterRows"].clone()).unwrap();
            assert_eq!(snapshot.characters.len(), 16);
            assert_eq!(snapshot.characters.len(), references.len());
            for (actual, reference) in snapshot.characters.iter().cloned().zip(references) {
                same(actual, reference);
            }
            let physical = snapshot
                .characters
                .iter()
                .find(|r| r.id == selected.id)
                .unwrap();
            assert_eq!(result.saved.is_some(), case["Success"].as_bool().unwrap());

            let packets = if let Some(saved) = result.saved {
                changes += 1;
                let id = case["Quest"].as_u64().unwrap();
                let job = case["Job"].as_u64().unwrap();
                let grow = case["Grow"].as_u64().unwrap();
                ids.insert(id);
                if label.starts_with("career-") {
                    matrix.insert((id, job, grow));
                }

                same(saved.character.clone(), row(&case["SelectedAfter"]));
                quest_complete::packets(
                    before_selected,
                    &saved.snapshot,
                    &saved.character,
                    result.quest,
                    result.exp,
                    now,
                )
                .unwrap()
            } else {
                assert_eq!(physical, before_selected, "exact no-op {label}");
                assert_eq!(snapshot.characters, before, "all roles unchanged {label}");
                quest_complete::failure_packets(&result).unwrap()
            };
            compare(&packets, &case["Frames"], label);
        }));
        if checked.is_err() {
            failures.push(label);
        }
    }
    assert!(failures.is_empty(), "parity mismatches: {failures:?}");
    assert_eq!(changes, 1013);
    assert_eq!(ids.len(), 244);
    assert_eq!(matrix.len(), 768);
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
    compare_tcp(&frames, initial);
    let role = store.characters(&account.id).unwrap().remove(0);
    compare_gameplay(&role, &row(&initial["SelectedAfter"]));
    assert_eq!(
        role.state().unwrap()["accepted_quests"],
        json!([3347, 3426])
    );
    let chain = source["Chain"].as_array().unwrap();
    assert_eq!(chain.len(), 2);
    for step in chain {
        request(&mut stream, &mut seq, 34, &decode(&step["Body"]));
        let frames = drain_to_idle(&mut stream);
        compare_tcp(&frames, step);
        compare_gameplay(
            &store.characters(&account.id).unwrap().remove(0),
            &row(&step["SelectedAfter"]),
        );
    }
    let completed = store.characters(&account.id).unwrap().remove(0);
    assert_eq!(completed.state().unwrap()["accepted_quests"], json!([]));
    assert_eq!(
        completed.state().unwrap()["completed_quests"],
        json!([3346, 3425, 3426, 3347])
    );
    request(&mut stream, &mut seq, 34, &decode(&chain[1]["Body"]));
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    assert_eq!(store.characters(&account.id).unwrap().remove(0), completed);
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
        json!([3346, 3425, 3426, 3347])
    );
    request(&mut stream, &mut seq, 34, &decode(&chain[1]["Body"]));
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    assert_eq!(reopened.characters(&account.id).unwrap().remove(0), saved);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_QUEST_MIDLINE_SOURCE_PASS ids=244 career-variants=768 cases={} saves={changes} item-rules=530 native-tcp=true chain=3 retry=true relogin=true",
        cases.len()
    );
}
