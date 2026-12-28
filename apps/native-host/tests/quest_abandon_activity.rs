#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    quest_abandon,
    selection_session::RequestedRoster,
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
    path::{Path, PathBuf},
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
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":mac})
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

fn activity_file(source: &Path, case: &Value) -> Option<PathBuf> {
    if case["Configuration"].is_null() {
        return None;
    }
    let path = source.with_file_name(format!(
        "activity-fixture-{}.json",
        case["Name"].as_str().unwrap()
    ));
    std::fs::write(&path, case["Configuration"].to_string()).unwrap();
    Some(path)
}

#[test]
#[ignore = "actual source C32 activity N21 profiles and real operator-file TCP; Actions only"]
fn actual_csharp_quest_abandon_activity() {
    let path = PathBuf::from(std::env::var("CSHARP_QUEST_ABANDON_JSON").unwrap());
    let source: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 22);
    let catalog: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/quest-catalog.json"
    ))
    .unwrap();
    let relevant = catalog["Rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["Event"].as_u64().unwrap() as u16)
        .filter(|&id| id != 0)
        .collect::<BTreeSet<_>>();
    assert_eq!(json!(relevant), source["Relevant"]);
    assert_eq!(relevant.len(), 10);
    let database = std::env::var("RUST_QUEST_ABANDON_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quest_abandon_rust_")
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
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let snapshot = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&snapshot, &before).unwrap();
        same(authority.row.clone(), row(&case["SelectedBefore"]));
        let file = activity_file(&path, case);
        let activity = quest_abandon::configured_quest_activity(file.as_deref()).unwrap();
        assert_eq!(json!(activity.visible_events), case["Visible"], "{label}");
        assert_eq!(
            json!(activity.sanctuary_week),
            case["SanctuaryWeek"],
            "{label}"
        );
        let now = case["Now"].as_i64().unwrap();
        let result = quest_abandon::execute_scoped(
            &store,
            quest_abandon::AbandonScope {
                row: Some(&before),
                account: Some(&account.id),
                body: &decode(&case["Body"]),
                now,
                authority: Some(&authority),
            },
        )
        .unwrap();
        assert!(result.failure.is_none(), "{label}");
        let saved = result.saved.unwrap();
        assert_eq!(
            json!(saved.snapshot.revision),
            case["AfterRevision"],
            "{label}"
        );
        assert_eq!(saved.snapshot.globals, case["AfterGlobals"], "{label}");
        same(saved.character.clone(), row(&case["PhysicalAfter"]));
        same(saved.character.clone(), row(&case["SelectedAfter"]));
        let packets = quest_abandon::packets(
            &before,
            &saved.snapshot,
            &saved.character,
            result.quest.unwrap(),
            now,
            &activity.view(),
        )
        .unwrap();
        compare(&packets, &case["Frames"], label);
    }
    // Source-valid operator files pass through the real hosted C32 branch,
    // not merely the direct catalog. Restart and retry on the resulting row.
    let mut tcp = 0;
    for name in [
        "mage",
        "alias-enabled",
        "alias-disabled",
        "sanctuary-last-week",
    ] {
        let initial = cases.iter().find(|case| case["Name"] == name).unwrap();
        seed(&mut sql, &account, initial);
        let now = initial["Now"].as_u64().unwrap() * 1000;
        let file = activity_file(&path, initial).unwrap();
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock_and_activity_file(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
            Some(file.clone()),
        )
        .unwrap();
        let (mut stream, mut seq) =
            join(addr, store.clone(), pending, &account, "aabbccddee77", now);
        let before = store.account_snapshot(&account.id).unwrap();
        request(&mut stream, &mut seq, 32, &decode(&initial["Body"]));
        let frames = drain_to_idle(&mut stream);
        assert_eq!(frames.len(), 5, "{name}");
        for (frame, expected) in frames.iter().zip(initial["Frames"].as_array().unwrap()) {
            let expected = decode(expected);
            assert_eq!(&frame[..3], &expected[..3], "{name}");
            if opcode(frame) == 32 || opcode(frame) == 21 {
                assert_eq!(&frame[16..], &expected[16..], "{name}");
            }
        }
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(
            after.characters[0].state().unwrap()["accepted_quests"],
            json!([])
        );
        assert_eq!(after.revision, before.revision + 1);
        drop(stream);
        game.stop();
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock_and_activity_file(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
            Some(file),
        )
        .unwrap();
        let (mut stream, mut seq) =
            join(addr, store.clone(), pending, &account, "aabbccddee78", now);
        let before = store.account_snapshot(&account.id).unwrap();
        request(&mut stream, &mut seq, 32, &decode(&initial["Body"]));
        let retry = drain_to_idle(&mut stream);
        assert_eq!(retry.len(), 1);
        assert_eq!(&retry[0][16..], &[0, 7, 0]);
        assert_eq!(
            store.account_snapshot(&account.id).unwrap().revision,
            before.revision
        );
        drop(stream);
        game.stop();
        tcp += 1;
    }
    assert_eq!(tcp, 4);
    println!(
        "NATIVE_QUEST_ABANDON_ACTIVITY_PASS cases={} events={} native-tcp={tcp} relogin=true",
        cases.len(),
        relevant.len()
    );
}
