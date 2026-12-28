#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    premium_state::PremiumView,
    skill_training,
    skills::{NativeTpCatalog, skill19_body},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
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
    for (i, character) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(character).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    rows
}
fn expected_frame(body: &[u8], expected: &Value, class: u8, opcode: u16) {
    let bytes = decode(expected);
    assert_eq!(
        encode_native_server_packet(
            MessageKey { class, opcode },
            u16::from_le_bytes(bytes[11..13].try_into().unwrap()),
            body,
            false
        )
        .unwrap(),
        bytes
    );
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

#[test]
#[ignore = "actual pinned CSharp training dispatch, MySQL fault and native TCP; Actions only"]
fn actual_csharp_skill_reset_sql_and_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_RESET_JSON").unwrap()).unwrap(),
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
    assert_eq!(cases.len(), 38);
    let database = std::env::var("RUST_SKILL_RESET_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_reset_rust_")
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
    let mut careers = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let selected = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER skill_training_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust training save failed'").unwrap();
        }
        let now = case["Now"].as_i64().unwrap();
        let result = skill_training::execute_reset(
            &store,
            selected.as_ref(),
            Some(&account.id),
            case["Phase"].as_str().unwrap(),
            &decode(&case["Body"]),
            now,
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER skill_training_fault").unwrap();
        }
        let frames = case["Frames"].as_array().unwrap();
        expected_frame(&result.ack, &frames[frames.len() - 1], 1, 483);
        let snapshot = store.account_snapshot(&account.id).unwrap();
        assert_eq!(
            snapshot.revision,
            case["AfterRevision"].as_i64().unwrap(),
            "{label}"
        );
        assert_eq!(snapshot.globals, case["AfterGlobals"], "{label}");
        let source_rows: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(snapshot.characters.len(), source_rows.len());
        for (actual, reference) in snapshot.characters.iter().cloned().zip(source_rows) {
            same(actual, reference);
        }
        if case["BeforeRevision"] == case["AfterRevision"] {
            assert_eq!(snapshot.characters, before, "raw no-op/failure {label}");
            assert!(result.saved.is_none());
        } else {
            changes += 1;
            assert!(result.saved.is_some(), "real save {label}");
            if label.starts_with("career-") {
                careers += 1;
            }
        }
        if frames.len() == 2 {
            let actual = result.saved.map(|p| p.character).or(selected).unwrap();
            same(actual.clone(), row(&case["SelectedAfter"]));
            let contract = PremiumView::read(&snapshot.globals, &account.id)
                .unwrap()
                .skill_contract(now);
            expected_frame(
                &skill19_body(&actual, NativeTpCatalog::pinned().unwrap(), contract).unwrap(),
                &frames[0],
                0,
                19,
            );
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
    }
    assert_eq!(careers, 16);
    assert!(changes >= 30);
    // Exercise real native TCP C483: selected role pays one rank then gets
    // exactly the C29 result and updated N19. Refusal cannot mutate state.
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
    request(&mut stream, &mut seq, 483, &decode(&initial["Body"]));
    let frames = drain_to_idle(&mut stream);
    assert_eq!(
        frames.iter().map(|f| (f[0], opcode(f))).collect::<Vec<_>>(),
        vec![(0, 19), (1, 483)]
    );
    assert_eq!(&frames[1][16..], &decode(&initial["Frames"][1])[16..]);
    let saved = store.characters(&account.id).unwrap().remove(0);
    let expected = row(&initial["SelectedAfter"]);
    assert_eq!(
        saved.state().unwrap()["skills"],
        expected.state().unwrap()["skills"]
    );
    assert_eq!(
        saved.state().unwrap()["sp_spent"],
        expected.state().unwrap()["sp_spent"]
    );
    assert_eq!(
        saved.state().unwrap()["title_actions"],
        expected.state().unwrap()["title_actions"]
    );
    let globals = store.world_globals().unwrap();
    let contract = PremiumView::read(&globals, &account.id)
        .unwrap()
        .skill_contract((now / 1000) as i64);
    assert_eq!(
        &frames[0][16..],
        skill19_body(&saved, NativeTpCatalog::pinned().unwrap(), contract).unwrap()
    );
    request(&mut stream, &mut seq, 483, &[0, 0]);
    let replay = drain_to_idle(&mut stream);
    assert_eq!(
        replay.iter().map(|f| (f[0], opcode(f))).collect::<Vec<_>>(),
        vec![(0, 19), (1, 483)]
    );
    assert_eq!(&replay[1][16..], &[1, 0, 0]);
    let after = store.characters(&account.id).unwrap().remove(0);
    assert_eq!(
        after.state().unwrap()["title_actions"],
        saved.state().unwrap()["title_actions"]
    );
    request(&mut stream, &mut seq, 483, &[2, 0]);
    let failed = drain_to_idle(&mut stream);
    assert_eq!(
        failed.iter().map(|f| (f[0], opcode(f))).collect::<Vec<_>>(),
        vec![(0, 19), (1, 483)]
    );
    assert_eq!(&failed[1][16..], &[0, 19, 0]);
    assert_eq!(store.characters(&account.id).unwrap().remove(0), after);
    drop(stream);
    game.stop();
    // A reset can first materialize title_actions. A fresh native host and
    // actual re-login must admit this saved row, rather than rejecting the
    // previously unknown field or applying the reset a second time.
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
    let later = now + 1000;
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee78"})
            )
            .unwrap(),
            later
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
        Arc::new(Clock(later)),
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
    let frames = drain_to_idle(&mut stream);
    assert!(
        frames
            .iter()
            .any(|f| opcode(f) == 4 && f[0] == 1 && f[16] == 1)
    );
    let reloaded = reopened.characters(&account.id).unwrap().remove(0);
    let before = after.state().unwrap();
    let state = reloaded.state().unwrap();
    for field in ["skills", "sp_spent", "title_actions", "skill_commands"] {
        assert_eq!(state[field], before[field], "relogin {field}");
    }
    let panel = frames
        .iter()
        .find(|f| f[0] == 0 && opcode(f) == 19)
        .expect("real C4 N19 panel");
    let globals = reopened.world_globals().unwrap();
    let contract = PremiumView::read(&globals, &account.id)
        .unwrap()
        .skill_contract((later / 1000) as i64);
    assert_eq!(
        &panel[16..],
        skill19_body(&reloaded, NativeTpCatalog::pinned().unwrap(), contract).unwrap()
    );
    drop(stream);
    game.stop();

    println!(
        "NATIVE_SKILL_RESET_SOURCE_PASS cases={} saves={changes} careers={careers} handler=C483 native-tcp=true relogin=true",
        cases.len()
    );
}
