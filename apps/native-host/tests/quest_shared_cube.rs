#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    quest_complete,
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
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

fn no_fixed(row: &CharacterRecord) -> bool {
    row.state()
        .unwrap()
        .get("inventory")
        .and_then(Value::as_array)
        .is_none_or(|bag| {
            bag.iter().all(|v| {
                !v.get(0)
                    .and_then(Value::as_i64)
                    .is_some_and(|slot| (363..=374).contains(&slot))
                    && !v
                        .get(1)
                        .and_then(Value::as_u64)
                        .and_then(|item| u32::try_from(item).ok())
                        .is_some_and(|item| {
                            dof100_domain::native_shared_materials::SharedMaterialKind::from_item(
                                item,
                            )
                            .is_some()
                        })
            })
        })
}
fn cube(snapshot: &NativeAccountSnapshot) -> i64 {
    snapshot.globals["AccountFixedMaterials"][&snapshot.account.id]["Counts"][4]
        .as_i64()
        .unwrap()
}
fn pool_revision(snapshot: &NativeAccountSnapshot) -> i64 {
    snapshot.globals["AccountFixedMaterials"][&snapshot.account.id]["Revision"]
        .as_i64()
        .unwrap()
}
fn wire_cube(frames: &[Vec<u8>]) -> u32 {
    let frame = frames
        .iter()
        .find(|f| f[0] == 0 && opcode(f) == 13 && f.get(16) == Some(&0))
        .expect("native main N13");
    let body = &frame[16..];
    let count = u16::from_le_bytes(body[3..5].try_into().unwrap()) as usize;
    assert_eq!(body.len(), 5 + 153 * count);
    body[5..]
        .chunks_exact(153)
        .map(|raw| dof100_wire::InventoryRow153::decode(raw).unwrap())
        .find(|r| r.slot == 367 && r.template == 3037)
        .map_or(0, |r| r.quantity)
}
fn open_selected(
    addr: std::net::SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    owner: &str,
    mac: &str,
    idx: u8,
    now: u64,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":owner,"password":synthetic_fixture::login_secret(),"mac":mac})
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
    request(&mut stream, &mut seq, 4, &[idx, 0]);
    let frames = drain_to_idle(&mut stream);
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq, frames)
}

#[test]
#[ignore = "actual pinned CSharp C34 account-fixed pool, MySQL fault and two-role native TCP; Actions only"]
fn actual_csharp_quest_shared_cube_sql_and_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_QUEST_SHARED_JSON").unwrap()).unwrap(),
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
    assert_eq!(cases.len(), 26);
    let database = std::env::var("RUST_QUEST_SHARED_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quest_shared_rust_")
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
            let live = store.account_snapshot(&account.id).unwrap();
            let cached = NativeAccountSnapshot {
                revision: case["SelectedSnapshotRevision"].as_i64().unwrap(),
                globals: case["SelectedSnapshotGlobals"].clone(),
                account: account.clone(),
                characters: serde_json::from_value(case["SelectedSnapshotRows"].clone()).unwrap(),
            };
            let selected = row(&case["SelectedBefore"]);
            assert_eq!(
                case["SelectedBeforeToken"].as_i64().unwrap(),
                pool_revision(&cached)
            );
            let physical = cached
                .characters
                .iter()
                .find(|r| r.id == selected.id)
                .unwrap();
            same(
                dof100_native_host::selection_switch::source_selected_runtime(&cached, physical)
                    .unwrap(),
                selected.clone(),
            );
            let fault = case["Fault"].as_bool().unwrap();
            if fault {
                sql.query_drop("CREATE TRIGGER quest_shared_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust shared quest world save failed'").unwrap();
            }
            let now = case["Now"].as_i64().unwrap();
            let result = quest_complete::execute_scoped(
                &store,
                quest_complete::FinishScope {
                    row: Some(&selected),
                    account: Some(&account.id),
                    current: true,
                    phase: case["Phase"].as_str().unwrap(),
                    body: &decode(&case["Body"]),
                    now,
                    selected_snapshot: Some(&cached),
                },
            )
            .unwrap();
            if fault {
                sql.query_drop("DROP TRIGGER quest_shared_fault").unwrap();
            }
            let after = store.account_snapshot(&account.id).unwrap();
            assert_eq!(
                after.revision,
                case["AfterRevision"].as_i64().unwrap(),
                "{label}"
            );
            assert_eq!(after.globals, case["AfterGlobals"], "{label}");
            let expected: Vec<CharacterRecord> =
                serde_json::from_value(case["AfterRows"].clone()).unwrap();
            let logical: Vec<CharacterRecord> =
                serde_json::from_value(case["LogicalAfterRows"].clone()).unwrap();
            assert_eq!(after.characters.len(), 2);
            for ((actual, expected), view) in
                after.characters.iter().cloned().zip(expected).zip(logical)
            {
                same(actual.clone(), expected);
                assert!(no_fixed(&actual));
                same(
                    dof100_native_host::selection_switch::source_selected_runtime(&after, &actual)
                        .unwrap(),
                    view,
                );
            }
            assert_eq!(result.saved.is_some(), case["Success"].as_bool().unwrap());
            let packets = if let Some(saved) = result.saved {
                changes += 1;
                let (prior, physical) = result.shared_before.as_ref().unwrap();
                assert_eq!(prior.revision, live.revision);
                assert_eq!(prior.globals, live.globals);
                same(
                    dof100_native_host::selection_switch::source_selected_runtime(
                        &saved.snapshot,
                        &saved.character,
                    )
                    .unwrap(),
                    row(&case["SelectedAfter"]),
                );
                quest_complete::packets_with_pool(
                    physical,
                    &saved.snapshot,
                    &saved.character,
                    result.quest,
                    result.exp,
                    now,
                    Some(prior),
                )
                .unwrap()
            } else {
                assert_eq!(after.characters, before);
                assert_eq!(after.globals, live.globals);
                assert_eq!(after.revision, live.revision);
                quest_complete::failure_packets(&result).unwrap()
            };
            compare(&packets, &case["Frames"], label);
        }));
        if checked.is_err() {
            failures.push(label);
        }
    }
    assert!(
        failures.is_empty(),
        "shared cube parity mismatches: {failures:?}"
    );
    assert_eq!(changes, 9);
    // Two sessions select different characters sharing a single native pool.
    // Before A grants, B sees 30 and keeps this revision. After A's C34 the
    // already selected B must fail, despite having enough at the stale view.
    let initial = &cases[0];
    seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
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
    let (mut b, mut bseq, bframes) =
        open_selected(addr, &auth, &account.id, "aabbccddee78", 1, now);
    assert_eq!(wire_cube(&bframes), 30);
    let (mut a, mut aseq, aframes) =
        open_selected(addr, &auth, &account.id, "aabbccddee77", 0, now);
    assert_eq!(wire_cube(&aframes), 30);
    request(&mut a, &mut aseq, 34, &[34, 0, 109, 12]); // 3181
    let granted = drain_to_idle(&mut a);
    assert!(
        granted
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 34 && f[16] == 1)
    );
    let display = granted
        .iter()
        .find(|f| {
            f[0] == 0
                && opcode(f) == 14
                && f.len() == 172
                && u16::from_le_bytes(f[19..21].try_into().unwrap()) == 367
        })
        .expect("shared N14 credit");
    assert_eq!(
        dof100_wire::InventoryRow153::decode(&display[19..])
            .unwrap()
            .quantity,
        60
    );
    let saved = store.account_snapshot(&account.id).unwrap();
    assert_eq!(cube(&saved), 60);
    request(&mut a, &mut aseq, 34, &[34, 0, 109, 12]);
    let retry = drain_to_idle(&mut a);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    request(&mut b, &mut bseq, 34, &[34, 0, 110, 12]); // 3182, same selected stale version
    let refused = drain_to_idle(&mut b);
    assert!(
        refused
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 34 && f[16..] == [0, 7, 0])
    );
    let unchanged = store.account_snapshot(&account.id).unwrap();
    assert_eq!(cube(&unchanged), 60);
    assert_eq!(pool_revision(&unchanged), pool_revision(&saved));
    assert_eq!(unchanged.characters, saved.characters);
    drop(a);
    drop(b);
    game.stop();
    // Fresh host/role selection observes the new pool and spends exactly 30.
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let later = now + 1000;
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
    let (mut stream, mut seq, frames) =
        open_selected(addr, &auth, &account.id, "aabbccddee79", 1, later);
    assert_eq!(wire_cube(&frames), 60);
    request(&mut stream, &mut seq, 34, &[34, 0, 110, 12]);
    let spent = drain_to_idle(&mut stream);
    assert!(
        spent
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 34 && f[16] == 1)
    );
    let display = spent
        .iter()
        .find(|f| {
            f[0] == 0
                && opcode(f) == 14
                && f.len() == 172
                && u16::from_le_bytes(f[19..21].try_into().unwrap()) == 367
        })
        .expect("shared N14 debit");
    assert_eq!(
        dof100_wire::InventoryRow153::decode(&display[19..])
            .unwrap()
            .quantity,
        30
    );
    let spent_state = reopened.account_snapshot(&account.id).unwrap();
    assert_eq!(cube(&spent_state), 30);
    assert_eq!(pool_revision(&spent_state), pool_revision(&saved) + 1);
    request(&mut stream, &mut seq, 34, &[34, 0, 110, 12]);
    let retry = drain_to_idle(&mut stream);
    assert_eq!(retry.len(), 1);
    assert_eq!(&retry[0][16..], &[0, 7, 0]);
    assert_eq!(
        reopened.account_snapshot(&account.id).unwrap().globals,
        spent_state.globals
    );
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let frames = drain_to_idle(&mut stream);
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    assert_eq!(wire_cube(&frames), 30);
    let final_state = reopened.account_snapshot(&account.id).unwrap();
    assert_eq!(
        final_state.characters[0].state().unwrap()["completed_quests"],
        json!([3180, 3181])
    );
    assert_eq!(
        final_state.characters[1].state().unwrap()["completed_quests"],
        json!([3181, 3182])
    );
    assert!(final_state.characters.iter().all(no_fixed));
    drop(stream);
    game.stop();
    println!(
        "NATIVE_QUEST_SHARED_SOURCE_PASS cases={} saves={changes} ids=3 sibling-view=true native-tcp=true retry=true relogin=true stale-rejected=true",
        cases.len()
    );
}
