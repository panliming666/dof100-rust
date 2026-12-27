use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    skin_slot_unlock::{self, Context},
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
            return Err(std::io::Error::other("Rust skin slot transport fault"));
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
    sql.query_drop("DROP TRIGGER IF EXISTS skin_fault").unwrap();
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
#[ignore = "actual C# C857 and C507 action230 handler with real MySQL; Actions only"]
fn actual_csharp_skin_slot_source_sql_packets_and_event_guards() {
    use std::collections::BTreeSet;
    let source: Value =
        serde_json::from_slice(&std::fs::read(std::env::var("SKIN_SOURCE_JSON").unwrap()).unwrap())
            .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("SKIN_RUST_COMMIT").unwrap()
    );
    assert_eq!(
        source["Ranges"],
        serde_json::json!([{"Item":490700411,"Range":121},{"Item":490703887,"Range":65},{"Item":490020769,"Range":65},{"Item":490022060,"Range":65}])
    );
    let database = std::env::var("RUST_SKIN_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skin_rust_")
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
    assert_eq!(cases.len(), 47);
    let activity_path =
        std::env::temp_dir().join(format!("skin_slot_source_{}.json", std::process::id()));
    let mut success = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let sibling = row(&case["BeforeSibling"]);
        let expected_after = row(&case["After"]);
        let body = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        std::fs::write(&activity_path, case["Activity"].to_string()).unwrap();
        let events = skin_slot_unlock::visible_coupon_events(Some(&activity_path)).unwrap();
        let source_events: BTreeSet<u16> =
            serde_json::from_value(case["VisibleEvents"].clone()).unwrap();
        assert_eq!(events, source_events, "{name}: operator event switches");
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            ordinary_channel: case["OrdinaryChannel"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            visible_events: &events,
            guild: (0, 0),
        };
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER skin_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust skin slot failure'").unwrap();
        }
        let outcome = skin_slot_unlock::execute(
            &store,
            Some(&selected),
            opcode,
            &body,
            &context,
            case["SelectedFixedRevision"].as_i64(),
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER skin_fault").unwrap();
        }
        let physical = sql_row(&mut sql, before.id);
        if let Some(prepared) = outcome.prepared.as_ref() {
            success += 1;
            assert_eq!(prepared.character, physical);
            let mut source_header = expected_after.clone();
            source_header.state_json = physical.state_json.clone();
            assert_eq!(physical, source_header, "{name}: physical row header");
            assert_eq!(
                physical.state().unwrap().to_string(),
                expected_after.state().unwrap().to_string(),
                "{name}: source physical property order"
            );
            let logical = dof100_native_host::selection_switch::source_selected_runtime(
                &prepared.snapshot,
                &prepared.character,
            )
            .unwrap();
            let original_logical = row(&case["SelectedAfter"]);
            assert_eq!(
                logical.state().unwrap(),
                original_logical.state().unwrap(),
                "{name}: original logical Selected after save, including source fixed projection"
            );
            assert_eq!(
                logical.state().unwrap().to_string(),
                original_logical.state().unwrap().to_string(),
                "{name}: original logical property order"
            );
            let mut source_logical_header = original_logical;
            source_logical_header.state_json = logical.state_json.clone();
            assert_eq!(
                logical, source_logical_header,
                "{name}: original logical header"
            );

            assert_eq!(
                physical.state().unwrap(),
                expected_after.state().unwrap(),
                "{name}: complete persisted character state"
            );
        } else {
            assert_eq!(physical, before, "{name}: no raw state change");
            assert_eq!(
                row(&case["SelectedAfter"]),
                selected,
                "{name}: original logical rejection unchanged"
            );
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
        let transport = skin_slot_unlock::publish_outcome(outcome, &context, |packet| {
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
        assert_eq!(transport.is_err(), fail_after >= 0);
        assert_eq!(writer.failed(), case["TransportFailed"].as_bool().unwrap());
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
                "{name}: committed coupon save survives failed send"
            );
        }
        let mut source_next = None;
        let mut rust_next = 0u16;
        for (i, (actual, expected)) in sent.frames.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(&actual[..7], &expected[..7], "{name}: frame header {i}");
            assert_eq!(
                actual[13..],
                expected[13..],
                "{name}: complete frame body {i}"
            );
            if actual[15] == 0 {
                let source_sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
                let rust_sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
                assert_eq!(source_sequence, source_next.unwrap_or(source_sequence));
                assert_eq!(rust_sequence, rust_next);
                if fail_after >= 0 {
                    assert_eq!(source_sequence, rust_sequence);
                }
                source_next = Some(source_sequence.wrapping_add(1));
                rust_next = rust_next.wrapping_add(1);
                for frame in [actual.as_slice(), expected.as_slice()] {
                    assert_eq!(
                        dof100_wire::checksum(&frame[11..]),
                        u32::from_le_bytes(frame[7..11].try_into().unwrap())
                    );
                }
            } else {
                assert_eq!(actual, &expected);
            }
        }
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}: world revision"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterWorld"]["Globals"],
            "{name}: world globals"
        );
        let account: String = sql
            .query_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id='skin_slot_account'",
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
    std::fs::remove_file(activity_path).unwrap();
    assert_eq!(success, 23);
    println!(
        "NATIVE_SKIN_SLOT_SOURCE_PASS cases={} commits={success} real-mysql=true source-frames=exact",
        cases.len()
    );
}

#[test]
#[ignore = "actual native-host TCP C857/C507 with real MySQL source fixture; GitHub Actions only"]
fn real_native_host_skin_slot_and_repeated_request() {
    for fixture_name in [
        "tcp-clean-first",
        "pixel-tcp-first",
        "airship-tcp-first",
        "shared-fixed-positive-tcp-first",
    ] {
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
        sync::Arc,
        time::Duration,
    };
    struct Clock(u64);
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0)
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
        serde_json::from_slice(&std::fs::read(std::env::var("SKIN_SOURCE_JSON").unwrap()).unwrap())
            .unwrap();
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == fixture_name)
        .unwrap();
    let database = std::env::var("RUST_SKIN_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skin_rust_")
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
                "ordinary dev C4 cannot admit dedicated TCP fixture: {error}; keys={:?}",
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
    let now = case["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"skin_slot_account","password":"skin_slot-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let activity_path = std::env::temp_dir().join(format!(
        "skin-slot-tcp-{}-{fixture_name}.json",
        std::process::id()
    ));
    std::fs::write(&activity_path, case["Activity"].to_string()).unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
        Some(activity_path.clone()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    send(&mut stream, 857, &[65, 0, 33, 0], &mut sequence);
    let rejected = through_barrier(&mut stream, &mut sequence);
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0][..3], [1, 89, 3]);
    assert_eq!(rejected[0][16..], [0, 0, 0, 33, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), initial);
    let report = [vec![0; 8], b"aabbccddee10".to_vec()].concat();
    send(&mut stream, 585, &report, &mut sequence);
    let account = b"skin_slot_account";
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
    assert_eq!(before.state().unwrap()["ex_equip_slot_stat"], 19);
    let rev_before = revision(&mut sql);
    for invalid in [&[65, 0, 33][..], &[65, 0, 33, 0, 0][..], &[65][..]] {
        send(&mut stream, 857, invalid, &mut sequence);
        let reply = through_barrier(&mut stream, &mut sequence);
        assert_eq!(reply.len(), 1);
        assert_eq!(reply[0][..3], [1, 89, 3]);
        assert_eq!(reply[0][16..], [0, u8::from(invalid.len() == 1), 0, 33, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev_before);
    }
    if matches!(fixture_name, "pixel-tcp-first" | "airship-tcp-first") {
        let mut disabled = case["Activity"].clone();
        disabled["MasterEnabled"] = serde_json::json!(false);
        std::fs::write(&activity_path, disabled.to_string()).unwrap();
        send(&mut stream, 857, &[65, 0, 33, 0], &mut sequence);
        let denied = through_barrier(&mut stream, &mut sequence);
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0][16..], [0, 0, 0, 33, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev_before);
        std::fs::write(&activity_path, case["Activity"].to_string()).unwrap();
    }
    if fixture_name == "shared-fixed-positive-tcp-first" {
        let mut action = [0; 19];
        action[0] = 65;
        action[7] = 230;
        send(&mut stream, 507, &action, &mut sequence);
    } else {
        send(&mut stream, 857, &[65, 0, 33, 0], &mut sequence);
    }
    let frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(frames.len(), 7);
    if fixture_name == "shared-fixed-positive-tcp-first" {
        assert_eq!(frames[0][..3], [1, 251, 1]);
        assert_eq!(frames[0][16..], [1, 65, 0, 0, 230, 0, 0, 0]);
    } else {
        assert_eq!(frames[0][..3], [1, 89, 3]);
        assert_eq!(frames[0][16..], [1, 33, 0]);
    }
    assert_eq!(frames[1][..3], [0, 13, 0]);
    assert_eq!(frames[6][..3], [0, 2, 0]);
    assert_eq!(frames[6][16 + 132], 51);
    let after = sql_row(&mut sql, initial.id);
    let state = after.state().unwrap();
    assert_eq!(state["ex_equip_slot_stat"], 51);
    assert!(
        state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row == &serde_json::json!([65, case["Item"], 1]))
    );
    let revision_after = revision(&mut sql);
    send(&mut stream, 857, &[65, 0, 33, 0], &mut sequence);
    let repeated = through_barrier(&mut stream, &mut sequence);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0][..3], [1, 89, 3]);
    assert_eq!(repeated[0][16..], [0, 0, 0, 33, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), after);
    assert_eq!(revision(&mut sql), revision_after);
    if fixture_name == "shared-fixed-positive-tcp-first" {
        let mut world = store.world_globals().unwrap();
        let rev = world["AccountFixedMaterials"]["skin_slot_account"]["Revision"]
            .as_i64()
            .unwrap();
        world["AccountFixedMaterials"]["skin_slot_account"]["Revision"] =
            serde_json::json!(rev + 2);
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",
            params! {"world"=>world.to_string()},
        )
        .unwrap();
        let old = sql_row(&mut sql, initial.id);
        let rev = revision(&mut sql);
        send(&mut stream, 857, &[121, 0, 11, 0], &mut sequence);
        let denied = through_barrier(&mut stream, &mut sequence);
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0][16..], [0, 0, 0, 11, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), old);
        assert_eq!(revision(&mut sql), rev);
    }
    let mut retired_stream = stream;
    let mut retired_sequence = sequence;
    send(&mut retired_stream, 7, &[], &mut retired_sequence);
    let _ = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(auth.login(br#"{"account":"skin_slot_account","password":"skin_slot-test-only","mac":"aabbccddee10"}"#,now).unwrap().status,200);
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
        "relogin C4"
    );
    let reopened = sql_row(&mut sql, initial.id);
    let reopened_state = reopened.state().unwrap();
    assert_eq!(reopened_state["ex_equip_slot_stat"], 51);
    assert!(
        reopened_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row == &serde_json::json!([65, case["Item"], 1]))
    );
    send(&mut stream, 857, &[65, 0, 33, 0], &mut sequence);
    let repeated = through_barrier(&mut stream, &mut sequence);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0][16..], [0, 0, 0, 33, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    assert!(
        entry
            .iter()
            .any(|f| f[..3] == [0, 13, 0] && f[16..] == frames[1][16..]),
        "relogin main bag matches original refresh"
    );
    assert!(
        entry
            .iter()
            .any(|f| f[..3] == [0, 2, 0] && f.get(16 + 132) == Some(&51)),
        "relogin publishes skin bit"
    );
    let old_revision = revision(&mut sql);
    send(
        &mut retired_stream,
        857,
        &[121, 0, 11, 0],
        &mut retired_sequence,
    );
    let late = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0][..3], [1, 89, 3]);
    assert_eq!(late[0][16..], [0, 0, 0, 11, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    assert_eq!(revision(&mut sql), old_revision);
    drop(retired_stream);
    send(&mut stream, 857, &[121, 0, 11, 0], &mut sequence);
    let aura = through_barrier(&mut stream, &mut sequence);
    assert_eq!(aura.len(), 7);
    assert_eq!(aura[0][16..], [1, 11, 0]);
    assert_eq!(aura[6][16 + 132], 59);
    let committed = sql_row(&mut sql, initial.id);
    assert_eq!(committed.state().unwrap()["ex_equip_slot_stat"], 59);
    assert!(
        committed.state().unwrap()["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r[1] != 490700411)
    );
    send(&mut stream, 857, &[121, 0, 11, 0], &mut sequence);
    let deny = through_barrier(&mut stream, &mut sequence);
    assert_eq!(deny.len(), 1);
    assert_eq!(deny[0][16..], [0, 0, 0, 11, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), committed);
    drop(stream);
    game.stop();
    std::fs::remove_file(activity_path).unwrap();
    println!(
        "NATIVE_SKIN_SLOT_TCP_PASS variant={fixture_name} commits=2 routes=857,507 repeated-rejected=true relogin=true retired-peer=true"
    );
}
