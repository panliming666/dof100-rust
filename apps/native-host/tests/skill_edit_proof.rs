#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    premium_state::PremiumView,
    skill_edit,
    skills::{NativeTpCatalog, skill19_body},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use dof100_wire::{MessageKey, NativeServerWriter, encode_native_server_packet};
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
struct RejectWrite<F> {
    attempts: usize,
    inspect: F,
}
impl<F: FnMut(&[u8])> Write for RejectWrite<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempts += 1;
        (self.inspect)(bytes);
        Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "ACK write failure",
        ))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn expected_frame(ack: &[u8], expected: &Value, opcode: u16) {
    let bytes = decode(expected);
    assert_eq!(
        encode_native_server_packet(
            MessageKey { class: 1, opcode },
            u16::from_le_bytes(bytes[11..13].try_into().unwrap()),
            ack,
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
#[ignore = "actual pinned CSharp skill edit dispatch, MySQL fault/row checks and native TCP; Actions only"]
fn actual_csharp_skill_edit_proof_sql_and_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_EDIT_PROOF_JSON").unwrap()).unwrap(),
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
    assert_eq!(cases.len(), 88);
    let database = std::env::var("RUST_SKILL_EDIT_PROOF_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_edit_proof_rust_")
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
    let mut failed_sends = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let selected = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER skill_edit_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust skill edit save failed'").unwrap();
        }
        let result = skill_edit::execute(
            &store,
            selected.as_ref(),
            Some(&account.id),
            case["Phase"].as_str().unwrap(),
            op,
            &decode(&case["Body"]),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER skill_edit_fault").unwrap();
        }
        if case["SendFault"].as_bool().unwrap() {
            assert!(case["TransportFailed"].as_bool().unwrap());
            assert!(case["Frames"].as_array().unwrap().is_empty());
            let did_save = result.saved.is_some();
            let mut live = selected;
            let mut owner_snapshot = None;
            let mut roster = vec![before.clone()];
            let mut writer = NativeServerWriter::new(RejectWrite {
                attempts: 0,
                inspect: |bytes: &[u8]| {
                    let reference = decode(&case["Attempted"]);
                    // Oracle starts at sequence zero; compare the entire failed frame.
                    assert_eq!(bytes, reference, "attempted ACK {label}");
                    let physical = store.account_snapshot(&account.id).unwrap();
                    assert_eq!(physical.revision, case["AtRevision"].as_i64().unwrap());
                    assert_eq!(physical.globals, case["GlobalsAtWrite"]);
                    same(physical.characters[0].clone(), row(&case["AtWrite"]));
                },
            });
            let send_error = result
                .publish(&mut live, &mut owner_snapshot, &mut roster, |ack| {
                    writer.write_packet(
                        MessageKey {
                            class: 1,
                            opcode: op,
                        },
                        ack,
                        false,
                    )
                })
                .unwrap_err();
            assert_eq!(send_error.kind(), io::ErrorKind::BrokenPipe);
            assert!(writer.failed());
            assert!(
                writer
                    .write_packet(
                        MessageKey {
                            class: 1,
                            opcode: op
                        },
                        &[1],
                        false
                    )
                    .is_err()
            );
            assert_eq!(
                writer.into_inner().attempts,
                1,
                "closed writer must not attempt another send"
            );
            let snapshot = store.account_snapshot(&account.id).unwrap();
            assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
            assert_eq!(snapshot.globals, case["AfterGlobals"]);
            same(snapshot.characters[0].clone(), row(&case["PhysicalAfter"]));
            assert_eq!(roster.len(), 1);
            same(roster[0].clone(), row(&case["PhysicalAfter"]));
            assert_eq!(owner_snapshot.is_some(), did_save);
            if let Some(updated) = owner_snapshot {
                assert_eq!(updated.characters, snapshot.characters);
            }
            if let Some(live) = live {
                same(live.clone(), row(&case["SelectedAfter"]));
                same(live, row(&case["SelectedAtWrite"]));
            } else {
                assert!(case["SelectedAfter"].is_null() && case["SelectedAtWrite"].is_null());
            }
            if !did_save {
                assert_eq!(snapshot.characters[0], before);
            }
            failed_sends += 1;
            continue;
        }
        assert_eq!(case["Frames"].as_array().unwrap().len(), 1);
        expected_frame(&result.ack, &case["Frames"][0], op);
        let snapshot = store.account_snapshot(&account.id).unwrap();
        assert_eq!(
            snapshot.revision,
            case["AfterRevision"].as_i64().unwrap(),
            "{label}"
        );
        assert_eq!(snapshot.globals, case["AfterGlobals"], "{label}");
        let physical = snapshot.characters[0].clone();
        same(physical.clone(), row(&case["PhysicalAfter"]));
        if case["BeforeRevision"] == case["AfterRevision"] {
            assert_eq!(physical, before, "raw no-op/rejected state {label}");
            assert!(result.saved.is_none());
        } else {
            changes += 1;
            assert!(result.saved.is_some(), "actual save {label}");
        }
        if !case["Panel19"].is_null() {
            let actual = result.saved.map(|p| p.character).or(selected).unwrap();
            same(actual.clone(), row(&case["SelectedAfter"]));
            let contract = PremiumView::read(&snapshot.globals, &account.id)
                .unwrap()
                .skill_contract(case["Now"].as_i64().unwrap());
            assert_eq!(
                skill19_body(&actual, NativeTpCatalog::pinned().unwrap(), contract).unwrap(),
                decode(&case["Panel19"]),
                "N19 {label}"
            );
        }
    }
    assert!(changes >= 13);
    assert_eq!(failed_sends, 44);
    // The selected fresh source fixture exercises the real native TCP handler
    // and durable state, not a parallel test-only dispatcher.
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
    // Editing a selected role and reloading a fresh SQL snapshot must yield
    // the same changed state. No N19 should appear before the explicit C485.
    let swap = decode(&initial["Body"]);
    request(&mut stream, &mut seq, 28, &swap);
    let frames = drain_to_idle(&mut stream);
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0][16..], &decode(&initial["Frames"][0])[16..]);
    let after_swap = store
        .characters(&account.id)
        .unwrap()
        .remove(0)
        .state()
        .unwrap();
    let expected = row(&initial["PhysicalAfter"]).state().unwrap();
    assert_eq!(after_swap["skills"], expected["skills"]);
    let map = cases
        .iter()
        .find(|c| c["Name"] == "save-map-after-swap")
        .unwrap();
    request(&mut stream, &mut seq, 331, &decode(&map["Body"]));
    let frames = drain_to_idle(&mut stream);
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0][16..], &decode(&map["Frames"][0])[16..]);
    let row = store.characters(&account.id).unwrap().remove(0);
    assert_eq!(
        row.state().unwrap()["skill_commands"],
        serde_json::from_str::<Value>(map["PhysicalAfter"]["StateJson"].as_str().unwrap()).unwrap()
            ["skill_commands"]
    );
    request(&mut stream, &mut seq, 485, &[]);
    let frames = drain_to_idle(&mut stream);
    let panel = frames
        .iter()
        .find(|f| f[0] == 0 && opcode(f) == 19)
        .unwrap();
    let globals = store.world_globals().unwrap();
    let contract = PremiumView::read(&globals, &account.id)
        .unwrap()
        .skill_contract((now / 1000) as i64);
    assert_eq!(
        &panel[16..],
        skill19_body(&row, NativeTpCatalog::pinned().unwrap(), contract).unwrap()
    );
    assert_eq!(
        &panel[16..],
        decode(&map["Panel19"]),
        "source combined map and slot panel"
    );
    drop(stream);
    game.stop();
    // An independent server/connection must reconstruct the same layout from
    // physical SQL; select and panel both exercise the real native client entry.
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
    let entry = drain_to_idle(&mut stream);
    assert!(
        entry
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    let panel = entry.iter().find(|f| f[0] == 0 && opcode(f) == 19).unwrap();
    assert_eq!(
        &panel[16..],
        decode(&map["Panel19"]),
        "source N19 after fresh login"
    );
    let persisted = reopened.characters(&account.id).unwrap().remove(0);
    assert_eq!(
        persisted.state().unwrap()["skills"],
        row.state().unwrap()["skills"]
    );
    assert_eq!(
        persisted.state().unwrap()["skill_commands"],
        row.state().unwrap()["skill_commands"]
    );
    let revision = reopened.account_snapshot(&account.id).unwrap().revision;
    request(&mut stream, &mut seq, 331, &decode(&map["Body"]));
    let repeated = drain_to_idle(&mut stream);
    assert_eq!(repeated.len(), 1);
    assert_eq!(&repeated[0][16..], &[1]);
    assert_eq!(
        reopened.account_snapshot(&account.id).unwrap().revision,
        revision
    );
    assert_eq!(
        reopened.characters(&account.id).unwrap().remove(0),
        persisted
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SKILL_EDIT_PROOF_SOURCE_PASS cases={} saves={changes} send-faults={failed_sends} handlers=C28,C331 native-tcp=C28,C331,C485 relogin=true",
        cases.len()
    );
}
