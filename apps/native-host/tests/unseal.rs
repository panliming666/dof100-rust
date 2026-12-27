use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    unseal::{self, Seal},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;

struct FaultWriter {
    fail_after: i64,
    frames: Vec<Vec<u8>>,
    attempts: usize,
}
impl std::io::Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let index = self.attempts;
        self.attempts += 1;
        if self.fail_after == index as i64 {
            return Err(std::io::Error::other("Rust unseal transport fault"));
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
fn seal(state: &Value, slot: i32) -> Seal {
    serde_json::from_value(state["unsealed"][slot.to_string()].clone()).unwrap()
}
fn view(mut value: Value, slot: i32, actual_seal: &Seal) -> Value {
    value["unsealed"][slot.to_string()] = serde_json::to_value(actual_seal).unwrap();
    value
}
fn body_with_roll(mut expected: Vec<u8>, seal: &Seal) -> Vec<u8> {
    // Only the random seal bytes differ. Decode independently observed source
    // and Rust state, validate each, and reconstruct the exact Rust expected
    // bytes with the Rust roll. Everything else is still an exact comparison.
    expected[74] = seal.count;
    expected[75..84].fill(0);
    for (i, field) in [&seal.ids, &seal.w1, &seal.w2].into_iter().enumerate() {
        expected[75 + i * 3..75 + i * 3 + field.len()].copy_from_slice(field);
    }
    expected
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
    sql.query_drop("DROP TRIGGER IF EXISTS unseal_fault")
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
#[ignore = "actual pinned C# C393 and isolated real MySQL; GitHub Actions only"]
fn actual_csharp_unseal_sql_random_boundaries_and_packet_order() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ECONOMY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("ECONOMY_RUST_COMMIT").unwrap()
    );
    let database = std::env::var("RUST_UNSEAL_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_unseal_rust_")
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
    struct Replay<'a>(std::slice::Iter<'a, Value>);
    impl dof100_native_host::ordinary3_combat::LootRandom for Replay<'_> {
        fn draw(
            &mut self,
            kind: dof100_native_host::ordinary3_combat::DrawKind,
            min: i64,
            max: i64,
        ) -> Result<i64, StoreError> {
            let expected = self.0.next().expect("unexpected extra RNG call");
            assert_eq!(
                kind,
                dof100_native_host::ordinary3_combat::DrawKind::NextMax
            );
            assert_eq!(min, 0);
            assert_eq!(max, expected["Max"].as_i64().unwrap());
            Ok(expected["Value"].as_i64().unwrap())
        }
    }
    let rolls = source["Rolls"].as_array().unwrap();
    assert_eq!(rolls.len(), 18);
    for expected in rolls {
        let mut random = Replay(expected["Draws"].as_array().unwrap().iter());
        let actual = unseal::roll(expected["Item"].as_i64().unwrap(), &mut random).unwrap();
        assert_eq!(
            actual,
            serde_json::from_value::<Seal>(expected["Seal"].clone()).unwrap()
        );
        assert!(random.0.next().is_none(), "Rust omitted source RNG calls");
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 39);
    let mut success = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let sibling = row(&case["BeforeSibling"]);
        let expected_after = row(&case["After"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let fault = case["Fault"].as_bool().unwrap();
        let owner = case["CurrentOwner"].as_bool().unwrap();
        if name == "shared-fixed-stale-same-count-first" {
            assert_eq!(before.state().unwrap()["inventory"][0][1], 20195);
            assert_ne!(case["SelectedFixedRevision"].as_i64(),case["BeforeWorld"]["Globals"]["AccountFixedMaterials"]["unseal_account"]["Revision"].as_i64());
        }
        if fault {
            sql.query_drop("CREATE TRIGGER unseal_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust unseal failure'").unwrap();
        }
        let actual = if owner {
            unseal::execute(
                &store,
                &selected,
                &request,
                now,
                case["SelectedFixedRevision"].as_i64(),
            )
            .unwrap()
        } else {
            None
        };
        if fault {
            sql.query_drop("DROP TRIGGER unseal_fault").unwrap();
        }
        let physical = sql_row(&mut sql, before.id);
        let frames = case["Frames"].as_array().unwrap();
        if let Some(actual) = actual {
            success += 1;
            let slot = case["Slot"].as_i64().unwrap() as i32;
            let item = case["Item"].as_i64().unwrap();
            let rust_seal = seal(&physical.state().unwrap(), slot);
            let source_seal = seal(&expected_after.state().unwrap(), slot);
            assert!(
                unseal::valid_roll(item, &rust_seal).unwrap(),
                "{name}: Rust observed roll"
            );
            assert!(
                unseal::valid_roll(item, &source_seal).unwrap(),
                "{name}: source observed roll"
            );
            assert_eq!(
                physical.state().unwrap(),
                view(expected_after.state().unwrap(), slot, &rust_seal),
                "{name}: full source physical JSON except observed random values"
            );
            let mut source_physical = expected_after.clone();
            source_physical.state_json = physical.state_json.clone();
            assert_eq!(
                physical, source_physical,
                "{name}: full physical role header and hidden revision"
            );
            assert_eq!(
                physical.state().unwrap().to_string(),
                view(expected_after.state().unwrap(), slot, &rust_seal).to_string(),
                "{name}: raw JSON property order after source mutation"
            );
            assert_eq!(actual.character, physical);
            assert_eq!(actual.packets.len(), 2, "{name}");
            let fail_after = case["SendFailureAfter"].as_i64().unwrap();
            assert_eq!(
                frames.len(),
                if fail_after < 0 {
                    2
                } else {
                    fail_after as usize
                },
                "{name}: original send prefix"
            );
            let mut writer = dof100_wire::NativeServerWriter::new(FaultWriter {
                fail_after,
                frames: Vec::new(),
                attempts: 0,
            });
            let publication = unseal::publish(&actual, |packet| {
                writer.write_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
            });
            assert_eq!(publication.is_err(), fail_after >= 0);
            assert_eq!(writer.failed(), case["TransportFailed"].as_bool().unwrap());
            let sent = writer.into_inner();
            assert_eq!(sent.frames.len(), frames.len());
            if fail_after >= 0 {
                assert_eq!(
                    sent.attempts,
                    case["WriteAttempts"].as_u64().unwrap() as usize
                );
                assert_eq!(case["TransportError"], "IOException");
                assert_eq!(
                    sql_row(&mut sql, before.id),
                    physical,
                    "{name}: committed row survives send failure"
                );
            }
            for (i, (packet, expected)) in actual.packets.iter().zip(frames).enumerate() {
                let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
                assert_eq!(
                    (packet.class, packet.opcode, packet.compressed),
                    (
                        expected[0],
                        u16::from_le_bytes([expected[1], expected[2]]),
                        expected[15] != 0
                    )
                );
                let wire = &sent.frames[i];
                assert_eq!(&wire[..7], &expected[..7], "{name}: native frame header");
                assert_eq!(&wire[11..16], &expected[11..16], "{name}: native sequence");
                assert_eq!(
                    dof100_wire::checksum(&wire[11..]),
                    u32::from_le_bytes(wire[7..11].try_into().unwrap())
                );
                assert_eq!(&wire[16..], &packet.body);
                let body = expected[16..].to_vec();
                if i == 0 {
                    assert_eq!(
                        body,
                        body_with_roll(body.clone(), &source_seal),
                        "{name}: source wire roll agrees with its persisted state"
                    );
                }
                assert_eq!(
                    packet.body,
                    if i == 0 {
                        body_with_roll(body, &rust_seal)
                    } else {
                        body
                    },
                    "{name} frame {i}"
                );
            }
        } else {
            assert!(frames.is_empty(), "{name}: source is not silent");
            assert_eq!(
                physical, before,
                "{name}: rejection leaves raw state untouched"
            );
            assert_eq!(
                expected_after, before,
                "{name}: source rejection row unchanged"
            );
        }
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}: source revision"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterWorld"]["Globals"],
            "{name}: world unchanged except revision"
        );
        let account: String = sql
            .query_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id='unseal_account'",
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&account).unwrap(),
            case["Account"],
            "{name}: independent account row is unchanged"
        );
        assert_eq!(
            sql_row(&mut sql, sibling.id),
            row(&case["AfterSibling"]),
            "{name}: unrelated role"
        );
    }
    assert_eq!(success, 15);
    println!(
        "NATIVE_UNSEAL_SOURCE_PASS cases={} commits={success} source-frames=exact-except-observed-roll real-mysql=true",
        cases.len()
    );
}

#[test]
#[ignore = "actual native-host TCP C393 with real MySQL source fixture; GitHub Actions only"]
fn real_native_host_unseal_and_repeated_request() {
    for fixture_name in ["tcp-clean-first", "shared-fixed-positive-first"] {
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
    fn try_send(
        stream: &mut TcpStream,
        opcode: u16,
        body: &[u8],
        sequence: &mut u16,
    ) -> io::Result<()> {
        let mut frame = vec![0; 13];
        frame[0] = 1;
        frame[1..3].copy_from_slice(&opcode.to_le_bytes());
        frame[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
        frame[11..13].copy_from_slice(&sequence.to_le_bytes());
        *sequence = sequence.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        stream.write_all(&frame)
    }
    fn send(stream: &mut TcpStream, opcode: u16, body: &[u8], sequence: &mut u16) {
        try_send(stream, opcode, body, sequence).unwrap();
    }
    fn try_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
        let mut header = [0; 16];
        stream.read_exact(&mut header)?;
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut full = header.to_vec();
        full.resize(size, 0);
        stream.read_exact(&mut full[16..])?;
        if full[15] == 0 {
            assert_eq!(
                dof100_wire::checksum(&full[11..]),
                u32::from_le_bytes(full[7..11].try_into().unwrap())
            );
        }
        Ok(full)
    }
    fn frame(stream: &mut TcpStream) -> Vec<u8> {
        try_frame(stream).unwrap()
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
    println!("UNSEAL_TCP_VARIANT {fixture_name}");
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ECONOMY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == fixture_name)
        .unwrap();
    let database = std::env::var("RUST_UNSEAL_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_unseal_rust_")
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
    let now = case["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"unseal_account","password":"unseal-test-only","mac":"aabbccddee10"}"#,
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
    send(&mut stream, 393, &[9, 0, 255, 255], &mut sequence);
    assert!(through_barrier(&mut stream, &mut sequence).is_empty());
    assert_eq!(sql_row(&mut sql, initial.id), initial);
    let report = [vec![0; 8], b"aabbccddee10".to_vec()].concat();
    send(&mut stream, 585, &report, &mut sequence);
    let account = b"unseal_account";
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
    let gold = before.state().unwrap()["gold"].as_u64().unwrap();
    assert!(gold >= 150);
    let request = [9, 0, 255, 255];
    let rev_before = revision(&mut sql);
    for malformed in [&request[..3], &[9, 0, 255, 255, 0][..], &[9, 0, 65, 0][..]] {
        send(&mut stream, 393, malformed, &mut sequence);
        assert!(through_barrier(&mut stream, &mut sequence).is_empty());
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev_before);
    }
    send(&mut stream, 393, &request, &mut sequence);
    let frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|f| f[..3] == [0, 14, 0]));
    let after = sql_row(&mut sql, initial.id);
    let after_state = after.state().unwrap();
    let actual = seal(&after_state, 9);
    assert!(unseal::valid_roll(20195, &actual).unwrap());
    assert_eq!(after_state["gold"], gold - 150);
    assert_eq!(frames[0][16 + 74], actual.count);
    let revision_after = revision(&mut sql);
    send(&mut stream, 393, &request, &mut sequence);
    assert!(through_barrier(&mut stream, &mut sequence).is_empty());
    assert_eq!(sql_row(&mut sql, initial.id), after);
    assert_eq!(revision(&mut sql), revision_after);
    // Re-select on a second independently authenticated peer while the
    // first is still connected. The untouched second target is a legal
    // charge, so a duplicate-on-already-sealed test cannot mask ownership.
    let mut retired_stream = stream;
    let mut retired_sequence = sequence;
    if fixture_name == "shared-fixed-positive-first" {
        let mut world = store.world_globals().unwrap();
        let rev = world["AccountFixedMaterials"]["unseal_account"]["Revision"]
            .as_i64()
            .unwrap();
        world["AccountFixedMaterials"]["unseal_account"]["Revision"] = serde_json::json!(rev + 2);
        // A separately committed sibling credit/debit leaves identical counts
        // and role JSON. The source oracle performs both actual commits.
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",
            params! {"world"=>world.to_string()},
        )
        .unwrap();
        let before = sql_row(&mut sql, initial.id);
        let rev = revision(&mut sql);
        send(
            &mut retired_stream,
            393,
            &[10, 0, 255, 255],
            &mut retired_sequence,
        );
        assert!(through_barrier(&mut retired_stream, &mut retired_sequence).is_empty());
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev);
    }
    // An already-online C4 is rejected by the original RegisterOnline.
    // First prove that the real server does not let another peer select.
    assert_eq!(
        auth.login(
            br#"{"account":"unseal_account","password":"unseal-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut duplicate = TcpStream::connect(address).unwrap();
    duplicate
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    frame(&mut duplicate);
    let mut duplicate_seq = 0;
    send(&mut duplicate, 585, &report, &mut duplicate_seq);
    send(&mut duplicate, 1, &login, &mut duplicate_seq);
    send(&mut duplicate, 8, &[], &mut duplicate_seq);
    let roster = through_barrier(&mut duplicate, &mut duplicate_seq);
    assert!(roster.iter().any(|f| f[..3] == [1, 1, 0] && f[16] == 1));
    send(&mut duplicate, 4, &[0, 0], &mut duplicate_seq);
    let mut closed = false;
    for _ in 0..12 {
        match try_frame(&mut duplicate) {
            Ok(f) => assert_ne!(f[..3], [1, 4, 0], "duplicate peer got C4 ACK"),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::BrokenPipe
                ) =>
            {
                closed = true;
                break;
            }
            Err(e) => panic!("duplicate selection must close the socket, not hang: {e}"),
        }
    }
    assert!(closed);
    drop(duplicate);
    // The original owner can return to roster without closing its TCP peer.
    send(&mut retired_stream, 7, &[], &mut retired_sequence);
    let _ = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(
        auth.login(
            br#"{"account":"unseal_account","password":"unseal-test-only","mac":"aabbccddee10"}"#,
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
    frame(&mut stream);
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
        "relogin C4 {fixture_name}"
    );
    let reopened = sql_row(&mut sql, initial.id);
    let state = reopened.state().unwrap();
    assert_eq!(state["gold"], gold - 150);
    assert_eq!(seal(&state, 9), actual);
    // The actual reconnect N13 bag includes the full persisted instance,
    // not merely an ACK and a raw SQL row the client cannot see.
    let bag = entry
        .iter()
        .find(|f| {
            f[..3] == [0, 13, 0]
                && f.get(16) == Some(&0)
                && f.len() >= 21
                && (f.len() - 21) % 153 == 0
        })
        .expect("main inventory N13");
    let found = bag[21..]
        .chunks_exact(153)
        .find(|r| r[..2] == 9u16.to_le_bytes())
        .expect("retained sorted bag slot9");
    assert_eq!(found, &frames[0][19..]);
    send(&mut stream, 393, &request, &mut sequence);
    assert!(through_barrier(&mut stream, &mut sequence).is_empty());
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    let retired_revision = revision(&mut sql);
    retired_stream
        .set_read_timeout(Some(Duration::from_millis(800)))
        .unwrap();
    let second = [10, 0, 255, 255];
    if try_send(&mut retired_stream, 393, &second, &mut retired_sequence).is_ok()
        && try_send(&mut retired_stream, 637, &[], &mut retired_sequence).is_ok()
    {
        // A source-retired socket may already be closed. If it is still
        // readable, no item or wallet mutation packet can precede its barrier.
        loop {
            match try_frame(&mut retired_stream) {
                Ok(f) if f[..3] == [1, 125, 2] => break,
                Ok(f) => assert_ne!(f[..3], [0, 14, 0], "retired peer published unseal"),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::BrokenPipe
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(e) => panic!("retired peer transport {e}"),
            }
        }
    }
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    assert_eq!(revision(&mut sql), retired_revision);
    drop(retired_stream);
    send(&mut stream, 393, &second, &mut sequence);
    let second_frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(second_frames.len(), 2);
    let after_second = sql_row(&mut sql, initial.id);
    assert_eq!(after_second.state().unwrap()["gold"], gold - 300);
    assert!(unseal::valid_roll(20195, &seal(&after_second.state().unwrap(), 10)).unwrap());
    send(&mut stream, 393, &second, &mut sequence);
    assert!(through_barrier(&mut stream, &mut sequence).is_empty());
    assert_eq!(sql_row(&mut sql, initial.id), after_second);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_UNSEAL_TCP_PASS variant={fixture_name} commits=2 repeated-silent=true relogin=true retired-peer=true raw-bag=true malformed-silent=true"
    );
}
