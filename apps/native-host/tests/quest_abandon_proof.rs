#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    quest_abandon::{self, AbandonCache, AbandonPublication, AbandonScope},
    quests::QuestEnvironment,
    selection_session::RequestedRoster,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, NativeServerWriter};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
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
    let sibling = row(&case["SiblingBefore"]);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,1,:row)",params!{"id"=>sibling.id,"owner"=>&sibling.account_id,"slot"=>sibling.slot,"name"=>&sibling.name,"row"=>serde_json::to_string(&sibling).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn compare(packets: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(packets.len(), expected.len(), "{label}");
    for (p, e) in packets.iter().zip(expected) {
        let e = decode(e);
        entry_frame::compare_entry_frame(p.clone(), e, label);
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

#[derive(Default)]
struct FaultWriter {
    fail_at: usize,
    attempts: Vec<Vec<u8>>,
    frames: Vec<Vec<u8>>,
}
impl Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempts.push(bytes.to_vec());
        if self.attempts.len() == self.fail_at {
            return Err(io::Error::other("fixture C32 send failed"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
#[ignore = "actual pinned source C32 and MySQL/send failure parity; Actions only"]
fn actual_csharp_quest_abandon_proof() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_QUEST_ABANDON_JSON").unwrap()).unwrap(),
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
    let events = BTreeSet::new();
    let env = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    let mut changes = 0;
    let mut failed_sends = 0;
    let mut sql_retries = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let mut cached = store.account_snapshot(&account.id).unwrap();
        cached.revision = case["CachedRevision"].as_i64().unwrap();
        cached.globals = case["CachedGlobals"].clone();
        let cached_row = row(&case["Cached"]);
        cached.characters[0] = cached_row.clone();
        cached.characters[1] = row(&case["CachedSibling"]);
        let mut roster = cached.characters.clone();
        let mut authorities = roster
            .iter()
            .map(|r| (r.id, RequestedRoster::from_physical(&cached, r).unwrap()))
            .collect::<BTreeMap<_, _>>();
        let mut selected = (!case["SelectedBefore"].is_null()).then_some(cached_row.clone());
        let mut accepted: Vec<u32> =
            serde_json::from_value(case["AcceptedBefore"].clone()).unwrap();
        for (r, expected) in roster.iter().zip(case["RosterBefore"].as_array().unwrap()) {
            same(authorities[&r.id].row.clone(), row(expected));
        }
        if selected.is_some() {
            same(
                authorities[&cached_row.id].row.clone(),
                row(&case["SelectedBefore"]),
            );
        }
        let mut owner_snapshot = Some(cached);
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER quest_abandon_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust quest abandon save failed'").unwrap();
        }
        let now = case["Now"].as_i64().unwrap();
        let result = if case["Retired"] == true {
            // Independently checked through the actual socket guard below.
            quest_abandon::AbandonResult {
                quest: None,
                saved: None,
                failure: Some(20),
            }
        } else {
            quest_abandon::execute_scoped(
                &store,
                AbandonScope {
                    row: selected.as_ref(),
                    account: Some(&account.id),
                    body: &decode(&case["Body"]),
                    now,
                    authority: selected.as_ref().and_then(|r| authorities.get(&r.id)),
                },
            )
            .unwrap()
        };
        if fault {
            sql.query_drop("DROP TRIGGER quest_abandon_fault").unwrap();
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
        same(snapshot.characters[1].clone(), row(&case["SiblingAfter"]));
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let mut writer = NativeServerWriter::new(FaultWriter {
            fail_at,
            ..Default::default()
        });
        let mut pending = Some(json!([123456, 1, 2, 3]));
        fn write_packet(
            writer: &mut NativeServerWriter<FaultWriter>,
            packet: EntryPacket,
        ) -> io::Result<()> {
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
        }
        let publication = if let Some(saved) = result.saved {
            changes += 1;
            quest_abandon::adopt_saved(
                saved,
                AbandonCache {
                    selected: &mut selected,
                    owner_snapshot: &mut owner_snapshot,
                    roster: &mut roster,
                    authority: &mut authorities,
                    accepted: &mut accepted,
                },
            )
            .unwrap();
            quest_abandon::publish_session(
                AbandonPublication {
                    before: &before,
                    snapshot: owner_snapshot.as_ref().unwrap(),
                    row: selected.as_ref().unwrap(),
                    quest: result.quest.unwrap(),
                    now,
                    environment: &env,
                    pending: &mut pending,
                },
                |packet| write_packet(&mut writer, packet),
            )
        } else {
            assert_eq!(physical, before, "raw rejected row {label}");
            write_packet(
                &mut writer,
                EntryPacket {
                    class: 1,
                    opcode: 32,
                    body: vec![0, result.failure.unwrap(), 0],
                    compressed: false,
                },
            )
        };
        if let Some(selected) = selected.as_ref() {
            same(
                authorities[&selected.id].row.clone(),
                row(&case["SelectedAfter"]),
            );
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
        assert_eq!(json!(accepted), case["AcceptedAfter"], "{label}");
        for (r, expected) in roster.iter().zip(case["RosterAfter"].as_array().unwrap()) {
            same(authorities[&r.id].row.clone(), row(expected));
        }
        assert_eq!(pending.is_some(), case["PendingAfter"] == true, "{label}");
        if fail_at > 0 {
            failed_sends += 1;
            assert!(publication.is_err() && writer.failed(), "{label}");
            assert!(
                writer
                    .write_packet(
                        MessageKey {
                            class: 0,
                            opcode: 21
                        },
                        &[],
                        false
                    )
                    .is_err()
            );
        } else {
            publication.unwrap();
        }
        let retry = &case["Retry"];
        if !retry.is_null() {
            let result = quest_abandon::execute_scoped(
                &store,
                AbandonScope {
                    row: selected.as_ref(),
                    account: Some(&account.id),
                    body: &decode(&case["Body"]),
                    now,
                    authority: selected.as_ref().and_then(|r| authorities.get(&r.id)),
                },
            )
            .unwrap();
            assert!(result.failure.is_none());
            quest_abandon::adopt_saved(
                result.saved.unwrap(),
                AbandonCache {
                    selected: &mut selected,
                    owner_snapshot: &mut owner_snapshot,
                    roster: &mut roster,
                    authority: &mut authorities,
                    accepted: &mut accepted,
                },
            )
            .unwrap();
            quest_abandon::publish_session(
                AbandonPublication {
                    before: &before,
                    snapshot: owner_snapshot.as_ref().unwrap(),
                    row: selected.as_ref().unwrap(),
                    quest: result.quest.unwrap(),
                    now,
                    environment: &env,
                    pending: &mut pending,
                },
                |packet| write_packet(&mut writer, packet),
            )
            .unwrap();
            let after = store.account_snapshot(&account.id).unwrap();
            same(after.characters[0].clone(), row(&retry["Physical"]));
            assert_eq!(after.characters[1], snapshot.characters[1]);
            assert_eq!(json!(after.revision), retry["Revision"]);
            assert_eq!(after.globals, retry["Globals"]);
            same(
                authorities[&cached_row.id].row.clone(),
                row(&retry["Selected"]),
            );
            assert_eq!(json!(accepted), retry["Accepted"]);
            for (r, expected) in roster.iter().zip(retry["Roster"].as_array().unwrap()) {
                same(authorities[&r.id].row.clone(), row(expected));
            }
            assert!(pending.is_none());
            sql_retries += 1;
        }
        let writes = writer.into_inner();
        let prefix = case["Frames"].as_array().unwrap().len();
        let attempts = case["Attempts"].as_array().unwrap().len();
        compare(&writes.frames[..prefix], &case["Frames"], label);
        compare(&writes.attempts[..attempts], &case["Attempts"], label);
        if retry.is_null() {
            assert_eq!(writes.frames.len(), prefix);
            assert_eq!(writes.attempts.len(), attempts);
        } else {
            compare(&writes.frames[prefix..], &retry["Frames"], label);
            compare(&writes.attempts[attempts..], &retry["Frames"], label);
        }
        for attempt in case["SendStates"].as_array().unwrap() {
            assert_eq!(attempt["Revision"], case["AfterRevision"], "{label}");
            assert_eq!(attempt["Physical"], case["PhysicalAfter"], "{label}");
            assert_eq!(attempt["Selected"], case["SelectedAfter"], "{label}");
            assert_eq!(attempt["Accepted"], case["AcceptedAfter"], "{label}");
            assert_eq!(attempt["Roster"], case["RosterAfter"], "{label}");
        }
    }
    assert!(changes > 25 && failed_sends >= 30);
    assert_eq!(sql_retries, 1);
    let initial = cases
        .iter()
        .find(|c| c["Name"] == "positive-pool" && c["FailAt"] == 0)
        .unwrap();
    seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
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
    let (mut stream, mut seq) = join(
        addr,
        store.clone(),
        pending.clone(),
        &account,
        "aabbccddee77",
        now,
    );
    let stale = cases
        .iter()
        .find(|c| c["Name"] == "stale-pool-same" && c["FailAt"] == 0)
        .unwrap();
    // Real TCP selected authority must reject a same-balance newer pool.
    let mut snapshot = store.account_snapshot(&account.id).unwrap();
    snapshot.globals["AccountFixedMaterials"][&account.id]["Revision"] =
        stale["BeforeGlobals"]["AccountFixedMaterials"][&account.id]["Revision"].clone();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision+1,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    request(&mut stream, &mut seq, 32, &decode(&initial["Body"]));
    let rejected = drain_to_idle(&mut stream);
    assert_eq!(rejected.len(), 1);
    assert_eq!(&rejected[0][16..], &decode(&stale["Frames"][0])[16..]);
    assert_eq!(
        store.account_snapshot(&account.id).unwrap().characters,
        snapshot.characters
    );
    drop(stream);
    game.stop();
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
    let (mut stream, mut seq) = join(addr, store.clone(), pending, &account, "aabbccddee78", now);
    request(&mut stream, &mut seq, 32, &decode(&initial["Body"]));
    let frames = drain_to_idle(&mut stream);
    let opcodes = frames.iter().map(|f| (f[0], opcode(f))).collect::<Vec<_>>();
    assert_eq!(
        opcodes,
        vec![(1, 32), (0, 345), (0, 561), (0, 342), (0, 21)]
    );
    assert_eq!(&frames[0][16..], &decode(&initial["Frames"][0])[16..]);
    let selected = store
        .characters(&account.id)
        .unwrap()
        .remove(0)
        .state()
        .unwrap();
    assert_eq!(selected["accepted_quests"], json!([]));
    drop(stream);
    game.stop();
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
    let (mut stream, mut seq) = join(addr, store.clone(), pending, &account, "aabbccddee79", now);
    request(&mut stream, &mut seq, 32, &decode(&initial["Body"]));
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_QUEST_ABANDON_PROOF_PASS cases={} saves={changes} failed-sends={failed_sends} sql-retries={sql_retries} handler=C32 native-tcp=true stale=true relogin=true retry=true",
        cases.len()
    );
}
