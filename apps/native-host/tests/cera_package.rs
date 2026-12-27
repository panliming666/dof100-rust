use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    cera_package::{self, Context},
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
            return Err(std::io::Error::other("Rust cera_package transport fault"));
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
    sql.query_drop("DROP TRIGGER IF EXISTS package_fault")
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
#[ignore = "actual source C510 cera_package and isolated real MySQL; Actions only"]
fn actual_csharp_package_sql_rewards_and_native_frames() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("PACKAGE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("PACKAGE_RUST_COMMIT").unwrap()
    );
    let catalog = cera_package::catalog().unwrap();
    assert_eq!(catalog["SourceId"], 490710857);
    let rewards = catalog["Rewards"].as_array().unwrap();
    assert_eq!(rewards.len(), 11);
    let actual_rewards = source["Rewards"].as_array().unwrap();
    assert_eq!(actual_rewards.len(), 11);
    for (rule, source_reward) in rewards.iter().zip(actual_rewards) {
        assert_eq!(rule[0], source_reward["Item"]);
        assert_eq!(rule[1], source_reward["Count"]);
        assert_eq!(source_reward["Kind"], "stackable");
    }
    let categories = source["Categories"].as_array().unwrap();
    assert_eq!(categories.len(), 12);
    for c in categories {
        let item = c["Item"].as_i64().unwrap();
        assert_eq!(
            (c["Range"].as_i64().unwrap(), c["End"].as_i64().unwrap()),
            (65, 120)
        );
        assert_eq!(c["Separate"], false);
        assert_eq!(c["Shared"], false);
        assert_eq!(c["VoucherDays"], 0);
        assert_eq!(c["Durability"], 0);
        if item != 490710857 {
            let rule = rewards
                .iter()
                .find(|r| r[0].as_i64() == Some(item))
                .unwrap();
            assert_eq!(rule[2], c["Capacity"], "source stack cap {item}");
        }
    }
    let database = std::env::var("RUST_PACKAGE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_package_rust_")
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
    assert_eq!(cases.len(), 42);
    let mut success = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let sibling = row(&case["BeforeSibling"]);
        let expected_after = row(&case["After"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let account_before: String = sql
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&before.account_id},
            )
            .unwrap()
            .unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["NowMs"].as_i64().unwrap() / 1000,
        };
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER package_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust cera_package failure'").unwrap();
        }
        let outcome = cera_package::execute(&store, Some(&selected), &request, &context).unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER package_fault").unwrap();
        }
        assert_eq!(
            outcome.prepared.is_some(),
            case["ExpectedCommit"].as_bool().unwrap(),
            "{name}: expected commit branch"
        );
        let physical = sql_row(&mut sql, before.id);
        if let Some(prepared) = outcome.prepared.as_ref() {
            success += 1;
            assert_eq!(prepared.character, physical);
            assert_eq!(
                physical.state().unwrap(),
                expected_after.state().unwrap(),
                "{name}: full original state"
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
        let transport = cera_package::publish(outcome, &context, |packet| {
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
        assert_eq!(
            sql_row(&mut sql, sibling.id),
            row(&case["AfterSibling"]),
            "{name}: sibling unchanged"
        );
        assert_eq!(
            case["BeforeAccount"], case["Account"],
            "{name}: source account/Cera unchanged"
        );
        let account: String = sql
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&before.account_id},
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            account, account_before,
            "{name}: Rust account/Cera unchanged"
        );
    }
    assert_eq!(success, 29);
    println!(
        "NATIVE_PACKAGE_SOURCE_PASS cases={} commits={success} real-mysql=true source-frames=exact",
        cases.len()
    );
}

#[test]
#[ignore = "actual native-host TCP fixed C510 package, SQL and re-login; Actions only"]
fn real_native_host_cera_package_and_relogin() {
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
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("PACKAGE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "tcp-clean-first")
        .unwrap();
    let database = std::env::var("RUST_PACKAGE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_package_rust_")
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
            br#"{"account":"package_account","password":"package-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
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
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
    send(&mut stream, 510, &request, &mut sequence);
    let rejected = through_barrier(&mut stream, &mut sequence);
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0][..3], [1, 254, 1]);
    assert_eq!(rejected[0][16..], [0, 4, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), initial);
    let report = [vec![0; 8], b"aabbccddee10".to_vec()].concat();
    send(&mut stream, 585, &report, &mut sequence);
    let account = b"package_account";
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
    send(&mut stream, 510, &request, &mut sequence);
    let frames = through_barrier(&mut stream, &mut sequence);
    let expected_frames = case["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), expected_frames.len());
    for (actual, expected) in frames.iter().zip(expected_frames) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(&actual[..3], &expected[..3]);
        assert_eq!(&actual[16..], &expected[16..]);
    }
    let after = sql_row(&mut sql, initial.id);
    let state = after.state().unwrap();
    let expected = row(&case["After"]).state().unwrap();
    assert_eq!(state["inventory"], expected["inventory"]);
    assert_eq!(state["pet_inventory"], expected["pet_inventory"]);
    assert_eq!(state["avatar_inventory"], expected["avatar_inventory"]);
    assert_eq!(state["gold"], 1000);
    let revision_after = revision(&mut sql);
    send(&mut stream, 510, &request, &mut sequence);
    let repeated = through_barrier(&mut stream, &mut sequence);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0][16..], [0, 4, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), after);
    assert_eq!(revision(&mut sql), revision_after);
    send(&mut stream, 3, &[0], &mut sequence);
    assert_eq!(frame(&mut stream)[..3], [1, 3, 0]);
    assert_eq!(stream.read(&mut [0]).unwrap(), 0);
    drop(stream);
    assert_eq!(
        auth.login(
            br#"{"account":"package_account","password":"package-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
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
        "cera_package re-login C4"
    );
    let reopened = sql_row(&mut sql, initial.id).state().unwrap();
    assert_eq!(reopened["inventory"], expected["inventory"]);
    assert_eq!(reopened["pet_inventory"], expected["pet_inventory"]);
    assert_eq!(reopened["avatar_inventory"], expected["avatar_inventory"]);
    println!("NATIVE_PACKAGE_TCP_PASS commits=1 repeated-rejected=true relogin=true");
    drop(stream);
    game.stop();
}
