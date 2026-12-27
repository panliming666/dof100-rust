use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    pet_rename::{self, Context},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;

struct FaultWriter {
    fail_after: i64,
    attempts: usize,
    frames: Vec<Vec<u8>>,
}
impl std::io::Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let index = self.attempts;
        self.attempts += 1;
        if self.fail_after == index as i64 {
            return Err(std::io::Error::other("Rust pet rename transport fault"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn sql_row(sql: &mut Conn, id: u16) -> CharacterRecord {
    let value: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&value).unwrap()
}
fn revision(sql: &mut Conn) -> i64 {
    sql.query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap()
}
fn setup(sql: &mut Conn, case: &Value) {
    sql.query_drop("DROP TRIGGER IF EXISTS pet_rename_fault")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>serde_json::to_string(&account).unwrap()},
    )
    .unwrap();
    for (i, role) in [row(&case["Before"]), row(&case["BeforeSibling"])]
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(role).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeWorld"]["Revision"].as_i64().unwrap(),"globals"=>case["BeforeWorld"]["Globals"].to_string()}).unwrap();
}

#[test]
#[ignore = "actual source C100 pet rename and isolated real MySQL; Actions only"]
fn actual_csharp_pet_rename_sql_cooldown_and_native_frames() {
    let source: Value =
        serde_json::from_slice(&std::fs::read(std::env::var("PET_SOURCE_JSON").unwrap()).unwrap())
            .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("PET_RUST_COMMIT").unwrap()
    );
    let eggs = include_str!("../resources/native-entry/pet-egg-catalog.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.parse::<u32>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(eggs.len(), 568);
    assert_eq!(
        eggs,
        serde_json::from_value::<Vec<u32>>(source["Eggs"].clone()).unwrap()
    );
    let database = std::env::var("RUST_PET_RENAME_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_pet_rename_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("{error}"),
    };
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 51);
    let mut success = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let sibling = row(&case["BeforeSibling"]);
        let expected_after = row(&case["After"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now_ms: case["NowMs"].as_i64().unwrap(),
            guild: (0, 0),
        };
        let fault = case["Fault"].as_bool().unwrap();
        if name == "shared-fixed-stale-same-count-first" {
            assert_ne!(case["SelectedFixedRevision"].as_i64(),case["BeforeWorld"]["Globals"]["AccountFixedMaterials"]["pet_rename_account"]["Revision"].as_i64());
        }
        if fault {
            sql.query_drop("CREATE TRIGGER pet_rename_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust pet rename failure'").unwrap();
        }
        let outcome = pet_rename::execute(
            &store,
            Some(&selected),
            &request,
            &context,
            case["SelectedFixedRevision"].as_i64(),
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER pet_rename_fault").unwrap();
        }
        let physical = sql_row(&mut sql, before.id);
        if let Some(prepared) = outcome.prepared.as_ref() {
            success += 1;
            assert_eq!(prepared.character, physical);
            let mut source_header = expected_after.clone();
            source_header.state_json = physical.state_json.clone();
            assert_eq!(physical, source_header, "{name}: full physical row header");
            let actual = physical.state().unwrap();
            let mut expected = expected_after.state().unwrap();
            let source_until = expected["pet_supply_until"]["25"].as_i64().unwrap();
            assert!(
                (context.now_ms + 10000..=case["AfterMs"].as_i64().unwrap() + 10000)
                    .contains(&source_until),
                "{name}: source real-clock cooldown"
            );
            assert_eq!(
                actual["pet_supply_until"]["25"],
                context.now_ms + 10000,
                "{name}: Rust trusted-clock cooldown"
            );
            expected["pet_supply_until"]["25"] = serde_json::json!(context.now_ms + 10000);
            assert_eq!(
                actual, expected,
                "{name}: complete persisted character state except observed source clock"
            );
            assert_eq!(
                actual.to_string(),
                expected.to_string(),
                "{name}: source physical property order except observed clock"
            );
        } else {
            assert_eq!(physical, before, "{name}: no raw state change");
            assert_eq!(
                expected_after, before,
                "{name}: original rejection has no state change"
            );
        }
        let fail_after = case["SendFailureAfter"].as_i64().unwrap();
        let mut writer = dof100_wire::NativeServerWriter::new(FaultWriter {
            fail_after,
            attempts: 0,
            frames: Vec::new(),
        });
        let transport = pet_rename::publish(outcome, &context, |packet| {
            writer
                .write_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
                .map_err(|_| StoreError::Unavailable)
        });
        assert_eq!(
            transport.is_err(),
            fail_after >= 0,
            "{name}: transport fault"
        );
        assert_eq!(
            writer.failed(),
            case["TransportFailed"].as_bool().unwrap(),
            "{name}: failed writer"
        );
        let sent = writer.into_inner();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            sent.frames.len(),
            frames.len(),
            "{name}: exact source send prefix"
        );
        if fail_after >= 0 {
            assert_eq!(
                sent.attempts,
                case["WriteAttempts"].as_u64().unwrap() as usize
            );
            assert_eq!(case["TransportError"], "IOException");
            assert_eq!(
                sql_row(&mut sql, before.id),
                physical,
                "{name}: commit survives send fault"
            );
            assert_eq!(
                row(&case["SelectedAfter"]),
                expected_after,
                "{name}: source adopts committed row"
            );
        }
        for (i, (actual, expected)) in sent.frames.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(&actual[..7], &expected[..7], "{name}: frame header {i}");
            assert_eq!(
                &actual[13..],
                &expected[13..],
                "{name}: complete frame body {i}"
            );
            if actual[15] == 0 {
                let source_sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
                let rust_sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
                assert_eq!(rust_sequence, i as u16);
                if i > 0 {
                    let previous = STANDARD.decode(frames[i - 1].as_str().unwrap()).unwrap();
                    let prev_sequence = u16::from_le_bytes(previous[11..13].try_into().unwrap());
                    assert_eq!(source_sequence, prev_sequence.wrapping_add(1));
                }
                assert_eq!(
                    dof100_wire::checksum(&actual[11..]),
                    u32::from_le_bytes(actual[7..11].try_into().unwrap())
                );
            }
        }
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}: source world revision"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterWorld"]["Globals"],
            "{name}: source world globals"
        );
        let account: String = sql
            .query_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id='pet_rename_account'",
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&account).unwrap(),
            case["Account"],
            "{name}: independent account row"
        );
        assert_eq!(
            sql_row(&mut sql, sibling.id),
            row(&case["AfterSibling"]),
            "{name}: sibling unchanged"
        );
    }
    let open_cases = source["OpenCases"].as_array().unwrap();
    assert_eq!(open_cases.len(), 14);
    for case in open_cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now_ms: case["NowMs"].as_i64().unwrap(),
            guild: (0, 0),
        };
        let reply = pet_rename::open_dialog(Some(&selected), &request, &context)
            .unwrap()
            .unwrap();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            frames.len(),
            1,
            "{name}: original opener sends only ack/reject"
        );
        let expected = STANDARD.decode(frames[0].as_str().unwrap()).unwrap();
        assert_eq!(
            (reply.class, reply.opcode, reply.compressed),
            (
                expected[0],
                u16::from_le_bytes([expected[1], expected[2]]),
                expected[15] != 0
            ),
            "{name}"
        );
        assert_eq!(reply.body, expected[16..], "{name}");
        assert_eq!(
            sql_row(&mut sql, before.id),
            before,
            "{name}: Rust no card/cooldown mutation"
        );
        assert_eq!(
            row(&case["After"]),
            before,
            "{name}: original no card/cooldown mutation"
        );
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}: revision unchanged"
        );
    }
    println!(
        "NATIVE_PET_RENAME_OPEN_PASS cases={} commits=0",
        open_cases.len()
    );
    assert_eq!(success, 23);
    println!(
        "NATIVE_PET_RENAME_SOURCE_PASS cases={} commits={success} real-mysql=true source-frames=exact",
        cases.len()
    );
}

#[test]
#[ignore = "actual native-host TCP C100 with real MySQL source fixture; GitHub Actions only"]
fn real_native_host_pet_rename_and_relogin() {
    for fixture_name in ["tcp-clean-first", "shared-fixed-positive-tcp-first"] {
        real_native_host_variant(fixture_name);
    }
}
fn real_native_host_variant(fixture_name: &str) {
    use dof100_native_host::{
        auth::{AuthService, PendingLogins},
        auth_http::HostClock,
        game::{NativeGameConfig, NativeGameServer},
    };
    use std::{
        io::{self, Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        },
        time::Duration,
    };
    struct Clock(AtomicU64);
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0.load(Ordering::SeqCst))
        }
    }
    fn send(stream: &mut TcpStream, opcode: u16, body: &[u8], sequence: &mut u16) {
        let mut frame = vec![0; 13];
        frame[0] = 1;
        frame[1..3].copy_from_slice(&opcode.to_le_bytes());
        frame[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
        frame[11..13].copy_from_slice(&sequence.to_le_bytes());
        *sequence = sequence.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        stream.write_all(&frame).unwrap();
    }
    fn frame(stream: &mut TcpStream) -> Vec<u8> {
        let mut header = [0; 16];
        stream.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut full = header.to_vec();
        full.resize(size, 0);
        stream.read_exact(&mut full[16..]).unwrap();
        if full[15] == 0 {
            assert_eq!(
                dof100_wire::checksum(&full[11..]),
                u32::from_le_bytes(full[7..11].try_into().unwrap())
            );
        }
        full
    }
    // A known C637 response marks the end of the preceding command stream:
    // read every frame before it, not merely the first success frame.
    fn through_barrier(stream: &mut TcpStream, sequence: &mut u16) -> Vec<Vec<u8>> {
        send(stream, 637, &[], sequence);
        let mut result = Vec::new();
        for _ in 0..400 {
            let frame = frame(stream);
            if frame[..3] == [1, 125, 2] {
                return result;
            }
            result.push(frame);
        }
        panic!("no C637 barrier");
    }
    let source: Value =
        serde_json::from_slice(&std::fs::read(std::env::var("PET_SOURCE_JSON").unwrap()).unwrap())
            .unwrap();
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == fixture_name)
        .unwrap();
    let database = std::env::var("RUST_PET_RENAME_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_pet_rename_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("{error}"),
    });
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    setup(&mut sql, case);
    let initial = row(&case["Before"]);
    dof100_native_host::town_entry::validate_ordinary_entry_character(&initial).unwrap_or_else(
        |error| {
            panic!(
                "ordinary dev C4 cannot admit dedicated source TCP fixture: {error}; keys={:?}",
                initial
                    .state()
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .keys()
                    .collect::<Vec<_>>()
            )
        },
    );
    let now = case["NowMs"].as_u64().unwrap();
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"pet_rename_account","password":"pet_rename-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
    send(&mut stream, 100, &request, &mut sequence);
    let rejected = through_barrier(&mut stream, &mut sequence);
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0][..3], [1, 100, 0]);
    assert_eq!(rejected[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), initial);
    let report = [vec![0; 8], b"aabbccddee10".to_vec()].concat();
    send(&mut stream, 585, &report, &mut sequence);
    let account = b"pet_rename_account";
    let mut login = Vec::new();
    login.extend((account.len() as u32).to_le_bytes());
    login.extend(account);
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.extend(512u32.to_le_bytes());
    login.extend([0; 526]);
    send(&mut stream, 1, &login, &mut sequence);
    send(&mut stream, 8, &[], &mut sequence);
    let roster = through_barrier(&mut stream, &mut sequence);
    // Source C8 publishes the character roster as N2 (class 0), not an
    // ACK8. Require both authenticated C1 and the original roster frame.
    assert!(roster.iter().any(|f| f[..3] == [1, 1, 0] && f[16] == 1));
    assert!(roster.iter().any(|f| f[..3] == [0, 2, 0]));
    send(&mut stream, 4, &[0, 0], &mut sequence);
    let entry = through_barrier(&mut stream, &mut sequence);
    assert!(
        entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "C4 frames: {:?}",
        entry
            .iter()
            .map(|f| (&f[..3], f.get(16).copied()))
            .collect::<Vec<_>>()
    );
    let before = sql_row(&mut sql, initial.id);
    assert_eq!(before.state().unwrap()["pet_inventory"][0]["Name"], "旧名");
    let open = source["OpenCases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "open-supply-first")
        .unwrap();
    let opener = STANDARD.decode(open["Request"].as_str().unwrap()).unwrap();
    send(&mut stream, 44, &opener, &mut sequence);
    let frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(frames.len(), 1);
    let expected = STANDARD
        .decode(open["Frames"][0].as_str().unwrap())
        .unwrap();
    assert_eq!(&frames[0][..3], &expected[..3]);
    assert_eq!(&frames[0][16..], &expected[16..]);
    assert_eq!(
        sql_row(&mut sql, initial.id),
        initial,
        "opening native dialog spends nothing"
    );
    let invalid_before = sql_row(&mut sql, initial.id);
    let invalid_revision = revision(&mut sql);
    for malformed in [&request[..6], &[216, 0, 7, 255, 255, 255, 255][..]] {
        send(&mut stream, 100, malformed, &mut sequence);
        let frames = through_barrier(&mut stream, &mut sequence);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0][..3], [1, 100, 0]);
        assert_eq!(frames[0][16..], [0, 20, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), invalid_before);
        assert_eq!(revision(&mut sql), invalid_revision);
    }
    send(&mut stream, 100, &request, &mut sequence);
    let frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(frames.len(), 7);
    assert_eq!(frames[0][..3], [1, 100, 0]);
    assert_eq!(frames[0][16..], [1, 216, 0, 7]);
    assert_eq!(frames[1][..3], [0, 101, 0]);
    assert_eq!(&frames[1][22..], b"abcdefghijklmnopqrst");
    assert_eq!(frames[6][..3], [0, 2, 0]);
    let after = sql_row(&mut sql, initial.id);
    let state = after.state().unwrap();
    assert_eq!(state["pet_inventory"][0]["Name"], "abcdefghijklmnopqrst");
    assert_eq!(state["pet_inventory"][1]["Name"], "旁宠");
    assert_eq!(state["pet_inventory"][2]["Serial"], 1);
    assert_eq!(state["pet_supply_until"]["25"], now + 10000);
    let revision_after = revision(&mut sql);
    send(&mut stream, 100, &request, &mut sequence);
    let repeated = through_barrier(&mut stream, &mut sequence);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), after);
    assert_eq!(revision(&mut sql), revision_after);
    let later = now + 10001;
    clock.0.store(later, Ordering::SeqCst);
    let second = [
        vec![216, 0, 7],
        6u32.to_le_bytes().to_vec(),
        b"Second".to_vec(),
    ]
    .concat();
    if fixture_name == "shared-fixed-positive-tcp-first" {
        let mut world = store.world_globals().unwrap();
        let rev = world["AccountFixedMaterials"]["pet_rename_account"]["Revision"]
            .as_i64()
            .unwrap();
        world["AccountFixedMaterials"]["pet_rename_account"]["Revision"] =
            serde_json::json!(rev + 2);
        // The C# oracle produces this exact same-count revision transition
        // through two sibling commits; the TCP fixture changes only the
        // account authority token while preserving character raw bytes.
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",
            params! {"world"=>world.to_string()},
        )
        .unwrap();
        let old = sql_row(&mut sql, initial.id);
        let rev = revision(&mut sql);
        send(&mut stream, 100, &second, &mut sequence);
        let denied = through_barrier(&mut stream, &mut sequence);
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0][16..], [0, 20, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), old);
        assert_eq!(revision(&mut sql), rev);
    }
    let mut retired_stream = stream;
    let mut retired_sequence = sequence;
    send(&mut retired_stream, 7, &[], &mut retired_sequence);
    let _ = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(auth.login(br#"{"account":"pet_rename_account","password":"pet_rename-test-only","mac":"aabbccddee10"}"#,later).unwrap().status,200);
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    send(&mut stream, 585, &report, &mut sequence);
    send(&mut stream, 1, &login, &mut sequence);
    send(&mut stream, 8, &[], &mut sequence);
    let roster = through_barrier(&mut stream, &mut sequence);
    assert!(roster.iter().any(|f| f[..3] == [1, 1, 0] && f[16] == 1));
    send(&mut stream, 4, &[0, 0], &mut sequence);
    let entry = through_barrier(&mut stream, &mut sequence);
    assert!(
        entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "pet rename re-login C4"
    );
    let reopened = sql_row(&mut sql, initial.id);
    assert_eq!(
        reopened.state().unwrap()["pet_inventory"][0]["Name"],
        "abcdefghijklmnopqrst"
    );
    assert_eq!(reopened.state().unwrap()["pet_inventory"][2]["Serial"], 1);
    let detail = frames
        .iter()
        .find(|f| f[..3] == [0, 105, 0])
        .expect("rename detail N105");
    assert!(
        entry
            .iter()
            .any(|f| f[..3] == [0, 105, 0] && f[16..] == detail[16..]),
        "actual reconnect shows same persisted pet details"
    );
    let old_revision = revision(&mut sql);
    send(&mut retired_stream, 100, &second, &mut retired_sequence);
    let late = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0][..3], [1, 100, 0]);
    assert_eq!(late[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    assert_eq!(revision(&mut sql), old_revision);
    drop(retired_stream);
    send(&mut stream, 100, &second, &mut sequence);
    let fresh = through_barrier(&mut stream, &mut sequence);
    assert_eq!(fresh.len(), 7);
    assert_eq!(fresh[0][16..], [1, 216, 0, 7]);
    let committed = sql_row(&mut sql, initial.id);
    assert_eq!(
        committed.state().unwrap()["pet_inventory"][0]["Name"],
        "Second"
    );
    assert_eq!(
        committed.state().unwrap()["pet_inventory"][1]["Name"],
        "旁宠"
    );
    assert!(
        committed.state().unwrap()["pet_inventory"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["Slot"] != 216)
    );
    send(&mut stream, 100, &second, &mut sequence);
    let deny = through_barrier(&mut stream, &mut sequence);
    assert_eq!(deny.len(), 1);
    assert_eq!(deny[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), committed);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_PET_RENAME_TCP_PASS variant={fixture_name} commits=2 repeated-rejected=true relogin=true retired-peer=true raw-details=true"
    );
}
