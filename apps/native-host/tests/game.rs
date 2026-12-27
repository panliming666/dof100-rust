use base64::{Engine, engine::general_purpose::STANDARD};
#[path = "support/appearance.rs"]
mod appearance;
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{
        AccountRecord, AccountRepository, CharacterRecord, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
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
fn config() -> NativeMysqlConfig {
    let database = std::env::var("RUST_GAME_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_game_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn compare_mail_document(mut actual: Value, expected: &Value) {
    let actual_mails = actual
        .get_mut("Mails")
        .and_then(Value::as_array_mut)
        .unwrap();
    let expected_mails = expected["Mails"].as_array().unwrap();
    assert_eq!(
        actual_mails.len(),
        expected_mails.len(),
        "mail creation is exactly once"
    );
    for (a, e) in actual_mails.iter_mut().zip(expected_mails) {
        assert_eq!(a["Id"], e["Id"]);
        for key in ["CreatedAt", "ExpiresAt"] {
            let delta = a[key].as_i64().unwrap() - e[key].as_i64().unwrap();
            assert!(delta.abs() <= 3, "real source clock {key}: {delta}");
        }
        assert_eq!(
            a["ExpiresAt"].as_i64().unwrap() - a["CreatedAt"].as_i64().unwrap(),
            e["ExpiresAt"].as_i64().unwrap() - e["CreatedAt"].as_i64().unwrap(),
            "mail lifetime"
        );
        a["CreatedAt"] = e["CreatedAt"].clone();
        a["ExpiresAt"] = e["ExpiresAt"].clone();
    }
    assert_eq!(
        actual, *expected,
        "complete persisted mailbox including receipts"
    );
}
fn response(stream: &mut TcpStream) -> Vec<u8> {
    let mut header = [0; 16];
    stream.read_exact(&mut header).unwrap();
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut bytes = vec![0; size as usize];
    bytes[..16].copy_from_slice(&header);
    stream.read_exact(&mut bytes[16..]).unwrap();
    bytes
}
fn compare_entry_frame(mut actual: Vec<u8>, expected: Vec<u8>, label: &str) {
    assert_eq!(&actual[..3], &expected[..3], "entry kind {label}");
    let opcode = u16::from_le_bytes(actual[1..3].try_into().unwrap());
    if actual[0] == 0 && opcode == 342 {
        assert_eq!(
            &actual[7..16],
            &expected[7..16],
            "compressed header {label}"
        );
        let mut rust = Vec::new();
        let mut csharp = Vec::new();
        flate2::read::ZlibDecoder::new(&actual[16..])
            .read_to_end(&mut rust)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut csharp)
            .unwrap();
        assert_eq!(rust, csharp, "compressed quest content {label}");
        return;
    }
    assert_eq!(
        actual.len(),
        expected.len(),
        "entry size {label} opcode {opcode}"
    );
    if actual[0] == 0 && opcode == 1 {
        let time = |frame: &[u8]| {
            let raw = frame[29..34]
                .iter()
                .map(|b| b.rotate_right(2) ^ 0xb5)
                .collect::<Vec<_>>();
            raw.iter()
                .enumerate()
                .fold(0u64, |n, (i, b)| n | (u64::from(*b & 127) << (i * 7)))
        };
        assert!(
            time(&actual).abs_diff(time(&expected)) <= 3,
            "entry channel timestamp {label}"
        );
        actual[29..34].copy_from_slice(&expected[29..34]);
        // The timestamp participates in native integrity; its encoder has
        // independent original-source vectors in the transport suite.
        actual[7..11].copy_from_slice(&expected[7..11]);
    }
    if actual[0] == 0 && matches!(opcode, 2 | 13) && actual.get(16) == Some(&1) {
        let before = dof100_wire::checksum(&actual[11..]);
        assert_eq!(
            before,
            u32::from_le_bytes(actual[7..11].try_into().unwrap()),
            "native appearance frame checksum"
        );
        if appearance::normalize(&mut actual[16..], &expected[16..], opcode == 2) {
            actual[7..11].copy_from_slice(&expected[7..11]);
        }
    }
    if actual[0] == 0 && matches!(opcode, 1755 | 66) {
        assert_eq!(
            dof100_wire::checksum(&actual[11..]),
            u32::from_le_bytes(actual[7..11].try_into().unwrap()),
            "native premium frame checksum {label}"
        );
        let offsets = if opcode == 1755 {
            assert_eq!(actual[16], expected[16], "active contract count {label}");
            assert_eq!(actual.len(), 17 + usize::from(actual[16]) * 9);
            (0..usize::from(actual[16]))
                .map(|index| 18 + index * 9)
                .collect::<Vec<_>>()
        } else {
            assert_eq!(actual.len(), 27);
            assert_eq!(
                &actual[16..19],
                &expected[16..19],
                "contract update selector {label}"
            );
            vec![19]
        };
        for at in offsets {
            let seconds = u64::from_le_bytes(actual[at..at + 8].try_into().unwrap());
            let original = u64::from_le_bytes(expected[at..at + 8].try_into().unwrap());
            if original == u64::from(u32::MAX) {
                assert_eq!(seconds, original, "solo perk sentinel {label}");
            } else {
                assert!(
                    seconds.abs_diff(original) <= 3,
                    "contract countdown {label}"
                );
            }
            actual[at..at + 8].copy_from_slice(&expected[at..at + 8]);
        }
        actual[7..11].copy_from_slice(&expected[7..11]);
    }
    for (at, (&a, &e)) in actual.iter().zip(&expected).enumerate().skip(16) {
        assert_eq!(a, e, "entry byte {at} {label} opcode {opcode}");
    }
    assert_eq!(
        &actual[..16],
        &expected[..16],
        "entry header {label} opcode {opcode}"
    );
}
fn http(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(stream,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    reply
}

#[test]
#[ignore = "actual C# TCP server, HTTP authentication and separate fresh native schema; GitHub Actions only"]
fn actual_csharp_tcp_http_pending_roster_and_creation() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let source = &source["Game"];
    let account: AccountRecord = serde_json::from_value(source["InitialAccount"].clone()).unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    assert!(
        store
            .create_account(
                &account.id,
                account.password_hash.as_deref().unwrap(),
                account.created
            )
            .unwrap()
    );
    let pending = Arc::new(PendingLogins::default());
    let clock = Arc::new(Clock(AtomicU64::new(
        source["Operations"][0]["Now"].as_u64().unwrap(),
    )));
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
        clock.clone(),
    )
    .unwrap();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_address = game_listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        game_listener,
        Arc::clone(&store),
        Arc::clone(&pending),
        NativeGameConfig {
            public_address: std::net::Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut stream: Option<TcpStream> = None;
    let mut compared = 0;
    for (step, operation) in source["Operations"].as_array().unwrap().iter().enumerate() {
        clock
            .0
            .store(operation["Now"].as_u64().unwrap(), Ordering::SeqCst);
        match operation["Kind"].as_str().unwrap() {
            "http" => assert_eq!(
                http(auth_address, &decode(&operation["Body"])),
                decode(&operation["Response"])
            ),
            "connect" => {
                stream = Some(TcpStream::connect(game_address).unwrap());
                let connection = stream.as_mut().unwrap();
                connection
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                connection.set_nodelay(true).unwrap();
                for frame in operation["Responses"].as_array().unwrap() {
                    assert_eq!(response(connection), decode(frame), "welcome frame {step}");
                    compared += 1;
                }
            }
            "send" | "exchange" => {
                let connection = stream.as_mut().unwrap();
                let request = decode(&operation["Request"]);
                // Exercise the same production reader with fragmented headers and bodies.
                for part in request.chunks(3) {
                    connection.write_all(part).unwrap();
                }
                if let Some(frames) = operation["Responses"].as_array() {
                    for frame in frames {
                        assert_eq!(
                            response(connection),
                            decode(frame),
                            "actual source TCP frame at step {step}"
                        );
                        compared += 1;
                    }
                }
            }
            kind => panic!("unknown actual game operation {kind}"),
        }
    }
    drop(stream);
    game.stop();
    auth.stop();
    let expected: CharacterRecord = serde_json::from_value(source["Role"].clone()).unwrap();
    let actual = store.characters("tcp_account").unwrap();
    assert_eq!(actual.len(), 1);
    assert_eq!(
        (actual[0].id, actual[0].slot, &actual[0].name),
        (expected.id, expected.slot, &expected.name)
    );
    assert_eq!(actual[0].state().unwrap(), expected.state().unwrap());
    let entry = &source["Entry"];
    let entry_snapshot = dof100_native_host::store::NativeAccountSnapshot {
        revision: entry["AfterWorld"]["Revision"].as_i64().unwrap(),
        globals: entry["AfterWorld"]["Globals"].clone(),
        account: account.clone(),
        characters: actual.clone(),
    };
    let entry_now = entry["Initial"]["BeforeMillis"].as_i64().unwrap() / 1000;
    let packets = dof100_native_host::town_entry::ordinary_entry_packets(
        &entry_snapshot,
        &actual[0],
        entry_now,
        true,
        true,
        &dof100_native_host::mailbox::TownMailbox::default(),
    )
    .unwrap();
    let expected_frames = entry["Initial"]["Frames"].as_array().unwrap();
    assert_eq!(
        packets.len(),
        expected_frames.len(),
        "complete original entry count"
    );
    assert!(packets.len() >= 117);
    let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
    for packet in &packets {
        writer
            .write_packet(
                dof100_wire::MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
            .unwrap();
    }
    let encoded = writer.into_inner();
    let mut cursor = std::io::Cursor::new(encoded);
    for (index, (packet, expected)) in packets.iter().zip(expected_frames).enumerate() {
        let mut header = [0; 16];
        cursor.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        let mut wire = vec![0; size];
        wire[..16].copy_from_slice(&header);
        cursor.read_exact(&mut wire[16..]).unwrap();
        compare_entry_frame(
            wire,
            decode(expected),
            &format!("projection {index} opcode {}", packet.opcode),
        );
    }
    println!(
        "NATIVE_COMPLETE_ENTRY_CSHARP_PASS frames={} pristine-role=true ordering=actual",
        packets.len()
    );
    assert!(
        pending
            .take("aabbccddee10", None, clock.0.load(Ordering::SeqCst))
            .unwrap()
            .is_none()
    );
    assert!(compared >= 30, "all source stream cases executed");
    let prep = &source["AradPrepare"];
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(std::env::var("RUST_GAME_TEST_DATABASE").unwrap()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>entry["BeforeWorld"]["Revision"].as_i64().unwrap(),"globals"=>entry["BeforeWorld"]["Globals"].to_string()}).unwrap();
    let fresh = store
        .prepare_ordinary_town_entry(&actual[0], entry_now, true, true)
        .unwrap();
    assert_eq!(fresh.packets.len(), expected_frames.len());
    let mut fresh_writer = dof100_wire::NativeServerWriter::new(Vec::new());
    for packet in &fresh.packets {
        fresh_writer
            .write_packet(
                dof100_wire::MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
            .unwrap();
    }
    let mut fresh_cursor = std::io::Cursor::new(fresh_writer.into_inner());
    let mut deterministic = 0;
    for (index, (packet, expected)) in fresh.packets.iter().zip(expected_frames).enumerate() {
        let mut header = [0; 16];
        fresh_cursor.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&header);
        fresh_cursor.read_exact(&mut frame[16..]).unwrap();
        // Daily attributes/formations are independently sampled from the
        // complete original catalog. Their source domains have separate
        // differential tests; do not seed production RNG from an oracle.
        if !matches!(packet.opcode, 1881 | 1969) {
            compare_entry_frame(frame, decode(expected), &format!("first admission {index}"));
            deterministic += 1;
        }
    }
    let fresh_reopened = NativeMysqlStore::open(config()).unwrap();
    assert_eq!(
        fresh_reopened.world_globals().unwrap(),
        fresh.snapshot.globals,
        "first initialized Arad state is durable"
    );
    assert!(fresh.snapshot.revision > entry["BeforeWorld"]["Revision"].as_i64().unwrap());
    let mut fresh_globals = fresh.snapshot.globals.clone();
    let mut original_globals = entry["AfterWorld"]["Globals"].clone();
    for globals in [&mut fresh_globals, &mut original_globals] {
        let data = &mut globals["AdventureAccounts"]["tcp_account"];
        for field in ["AradState", "ChallengeState"] {
            data[field] = serde_json::from_str(data[field].as_str().unwrap()).unwrap();
        }
        let campaign = &mut data["AradState"]["Campaign"];
        for field in ["DailyAttributes", "LimitRegion", "Formation"] {
            campaign.as_object_mut().unwrap().remove(field);
        }
    }
    let original_finished = original_globals["AdventureAccounts"]["tcp_account"]["ChallengeState"]
        ["Finished"]
        .as_object()
        .unwrap()
        .clone();
    for (key, at) in original_finished {
        let actual_at =
            fresh_globals["AdventureAccounts"]["tcp_account"]["ChallengeState"]["Finished"][&key]
                .as_i64()
                .unwrap();
        assert!(
            actual_at.abs_diff(at.as_i64().unwrap()) <= 3,
            "first entry challenge timestamp {key}"
        );
        fresh_globals["AdventureAccounts"]["tcp_account"]["ChallengeState"]["Finished"][&key] =
            serde_json::json!(0);
        original_globals["AdventureAccounts"]["tcp_account"]["ChallengeState"]["Finished"][&key] =
            serde_json::json!(0);
    }
    assert_eq!(
        fresh_globals, original_globals,
        "first entry source state outside independent random values and bounded timestamps"
    );
    println!(
        "NATIVE_FRESH_ENTRY_PASS frames={} source-identical={deterministic} random=independent-source-catalog reopen=durable",
        fresh.packets.len()
    );
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params!{"revision"=>prep["Before"]["Revision"].as_i64().unwrap(),"globals"=>prep["Before"]["Globals"].to_string()}).unwrap();
    let prepared = store
        .prepare_arad_overview(&actual[0], prep["Now"].as_i64().unwrap(), true, 0)
        .unwrap();
    for (packet, expected) in prepared
        .notifications
        .iter()
        .zip(prep["Packets"].as_array().unwrap())
    {
        assert_eq!(
            u64::from(packet.opcode),
            expected["Opcode"].as_u64().unwrap()
        );
        assert_eq!(
            packet.body,
            decode(&expected["Body"]),
            "committed Arad notification {}",
            packet.opcode
        );
    }
    assert_eq!(prepared.notifications.len(), 9);
    let mut actual_globals = prepared.snapshot.globals.clone();
    let mut expected_globals = prep["After"]["Globals"].clone();
    for globals in [&mut actual_globals, &mut expected_globals] {
        let team = &mut globals["AdventureAccounts"]["tcp_account"];
        for key in ["AradState", "ChallengeState"] {
            let text = team[key].as_str().unwrap();
            if !text.is_empty() {
                team[key] = serde_json::from_str(text).unwrap();
            }
        }
    }
    assert_eq!(
        actual_globals, expected_globals,
        "actual original account overview SQL state"
    );
    let reopened = NativeMysqlStore::open(config()).unwrap();
    assert_eq!(reopened.world_globals().unwrap(), prepared.snapshot.globals);
    let stable_revision = reopened.world_revision().unwrap();
    let again = reopened
        .prepare_arad_overview(&actual[0], prep["Now"].as_i64().unwrap(), true, 0)
        .unwrap();
    assert_eq!(
        again.snapshot.revision, stable_revision,
        "same read does not write again"
    );
    let mut stale = actual[0].clone();
    stale.state_json = "{}".to_owned();
    assert!(matches!(
        reopened.prepare_arad_overview(&stale, prep["Now"].as_i64().unwrap(), true, 0),
        Err(StoreError::RevisionConflict)
    ));
    let mut wrong = actual[0].clone();
    wrong.account_id = "wrong_account".to_owned();
    assert!(
        reopened
            .prepare_arad_overview(&wrong, prep["Now"].as_i64().unwrap(), true, 0)
            .is_err()
    );
    let mut empty_arad = prepared.snapshot.globals.clone();
    empty_arad["AdventureAccounts"]["tcp_account"]["AradState"] = serde_json::json!("");
    sql.exec_drop(
        "UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1",
        params! {"globals"=>empty_arad.to_string()},
    )
    .unwrap();
    let before_rollback = reopened.world_revision().unwrap();
    sql.query_drop("CREATE TRIGGER arad_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rollback fixture'").unwrap();
    assert!(matches!(
        reopened.prepare_arad_overview(&actual[0], prep["Now"].as_i64().unwrap(), true, 0),
        Err(StoreError::Unavailable)
    ));
    sql.query_drop("DROP TRIGGER arad_rollback").unwrap();
    assert_eq!(reopened.world_revision().unwrap(), before_rollback);
    assert_eq!(
        reopened.world_globals().unwrap(),
        empty_arad,
        "no partial reset after failed commit"
    );
    empty_arad["AdventureAccounts"]["tcp_account"]["AradState"] = serde_json::json!("{");
    sql.exec_drop(
        "UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
        params! {"globals"=>empty_arad.to_string()},
    )
    .unwrap();
    assert!(matches!(
        reopened.prepare_arad_overview(&actual[0], prep["Now"].as_i64().unwrap(), true, 0),
        Err(StoreError::InvalidRecord)
    ));
    assert_eq!(
        reopened.world_globals().unwrap(),
        empty_arad,
        "corrupt saved roster is never reset"
    );
    println!(
        "NATIVE_ARAD_TRANSACTION_CSHARP_PASS notifications=9 rollback=actual reopen=durable stale-and-owner=reject corrupt=preserved"
    );
    let town = &source["TownTrace"];
    let expected_histories = town["HistoryCount"].as_u64().unwrap() as usize;
    let entry_count = town["EntryCount"].as_u64().unwrap();
    assert_eq!((expected_histories, entry_count), (204, 222));
    assert_eq!(town["PersonalCargoCount"], 16);
    assert_eq!(town["AccountCargoCount"], 16);
    assert_eq!(town["BagPeriodCount"], 8);
    assert_eq!(town["PremiumCount"], 16);
    assert_eq!(town["SocialCount"], 16);
    assert_eq!(town["TutorialCount"], 16);
    assert_eq!(town["RoomCount"], 18);
    let mut rollback_globals = town["Before"]["Globals"].clone();
    rollback_globals["AdventureAccounts"]["tcp_account"]["LoginDay"] = serde_json::json!(0);
    sql.exec_drop(
        "UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1",
        params! {"globals"=>rollback_globals.to_string()},
    )
    .unwrap();
    let before_entry_rollback = store.world_revision().unwrap();
    let town_now = town["Operations"][0]["Now"].as_i64().unwrap() / 1000;
    sql.query_drop("CREATE TRIGGER entry_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated entry rollback fixture'").unwrap();
    assert!(matches!(
        store.prepare_ordinary_town_entry(&actual[0], town_now, true, false),
        Err(StoreError::Unavailable)
    ));
    sql.query_drop("DROP TRIGGER entry_rollback").unwrap();
    assert_eq!(store.world_revision().unwrap(), before_entry_rollback);
    assert_eq!(
        store.world_globals().unwrap(),
        rollback_globals,
        "failed admission preserves all login and Arad state"
    );
    assert_eq!(
        store.characters("tcp_account").unwrap(),
        actual,
        "failed admission preserves character"
    );
    let mut stale_entry = actual[0].clone();
    let mut state = stale_entry.state().unwrap();
    state["gold"] = serde_json::json!(1);
    stale_entry.state_json = state.to_string();
    assert!(matches!(
        store.prepare_ordinary_town_entry(&stale_entry, town_now, true, false),
        Err(StoreError::RevisionConflict)
    ));
    assert_eq!(store.world_revision().unwrap(), before_entry_rollback);
    println!("NATIVE_ENTRY_TRANSACTION_PASS rollback=actual stale=reject state=unchanged");
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>town["Before"]["Revision"].as_i64().unwrap(),"globals"=>town["Before"]["Globals"].to_string()}).unwrap();
    let town_auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let town_auth_address = town_auth_listener.local_addr().unwrap();
    let town_pending = Arc::new(PendingLogins::default());
    let town_auth = AuthHttpServer::start_with_clock(
        town_auth_listener,
        Arc::new(AuthService::new(
            Arc::clone(&store),
            Arc::clone(&town_pending),
        )),
        clock.clone(),
    )
    .unwrap();
    let town_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let town_address = town_listener.local_addr().unwrap();
    let town_game = NativeGameServer::start_with_clock(
        town_listener,
        Arc::clone(&store),
        town_pending,
        NativeGameConfig {
            public_address: std::net::Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut connection: Option<TcpStream> = None;
    let mut town_compared = 0;
    let mut competing_rejected = false;
    let mut history_cases = 0;
    let mut history_checks = 0;
    let mut mail_rollback_checked = false;
    let mut grave_rollback_checked = false;
    let mut festival_checks = 0;
    let mut guild_rollback_checked = false;
    let mut appearance_rollback_checked = false;
    let mut appearance_checks = 0;
    let mut craft_checks = 0;
    let mut craft_rollback_checked = false;
    let mut medal_rune_checks = 0;
    let mut medal_rollback_checked = false;
    let mut cargo_checks = [0usize; 3];
    let mut cargo_rollback_checks = 0usize;
    let mut account_entry_checks = [0usize; 3];
    for (step, operation) in town["Operations"].as_array().unwrap().iter().enumerate() {
        clock
            .0
            .store(operation["Now"].as_u64().unwrap(), Ordering::SeqCst);
        match operation["Kind"].as_str().unwrap() {
            "native-record" => {
                let row: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                assert_eq!((row.id, row.account_id.as_str()), (1, "tcp_account"));
                for (index, account) in operation["OtherAccounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                {
                    sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record) AS incoming ON DUPLICATE KEY UPDATE snapshot_json=incoming.snapshot_json", params!{"id"=>account["Id"].as_str().unwrap(),"ordinal"=>index+1,"record"=>account.to_string()}).unwrap();
                }
                sql.query_drop("DELETE FROM cn100_characters WHERE account_id<>'tcp_account'")
                    .unwrap();
                for (index, other) in operation["OtherRows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                {
                    let other: CharacterRecord = serde_json::from_value(other.clone()).unwrap();
                    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:record)", params!{"id"=>other.id,"account"=>&other.account_id,"slot"=>other.slot,"name"=>&other.name,"ordinal"=>index+1,"record"=>serde_json::to_string(&other).unwrap()}).unwrap();
                }
                sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=1 AND account_id='tcp_account'",params!{"row"=>serde_json::to_string(&row).unwrap()}).unwrap();
                sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>operation["World"]["Revision"].as_i64().unwrap(),"globals"=>operation["World"]["Globals"].to_string()}).unwrap();
                sql.query_drop("DELETE FROM cn100_documents").unwrap();
                for document in operation["Documents"].as_array().unwrap() {
                    sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
                }
                if row.level == 100
                    && operation["Documents"].as_array().unwrap().is_empty()
                    && !mail_rollback_checked
                {
                    let before = store.world_globals().unwrap();
                    sql.query_drop("CREATE TRIGGER reject_mail_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected mail admission rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_mail_admission")
                        .unwrap();
                    assert!(
                        store.native_document("auction-mailbox").unwrap().is_none(),
                        "mail insert rolled back with failed world commit"
                    );
                    assert_eq!(
                        store.characters("tcp_account").unwrap()[0],
                        row,
                        "delivery marker rolled back"
                    );
                    assert_eq!(store.world_globals().unwrap(), before);
                    mail_rollback_checked = true;
                }
                let owes_grave = operation["Documents"].as_array().unwrap().iter().any(|d| {
                    let debt = &d["Payload"]["Festivals"]["tcp_account"]["Grave"]["Due"]
                        [row.id.to_string()];
                    debt["Amount"].as_i64().is_some_and(|v| v > 0)
                        || debt["Jar"].as_u64().is_some_and(|v| v > 0)
                });
                if owes_grave && !grave_rollback_checked {
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_grave_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected grave recovery rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_grave_admission")
                        .unwrap();
                    assert_eq!(
                        store.native_document("auction-mailbox").unwrap(),
                        mailbox,
                        "debt removal and reward mail both rolled back"
                    );
                    assert_eq!(store.characters("tcp_account").unwrap()[0], row);
                    assert_eq!(store.world_globals().unwrap(), before);
                    grave_rollback_checked = true;
                }
                if operation["World"]["Globals"]["Guilds"]["People"]["1"]["ElixirUntil"]
                    .as_i64()
                    .is_some_and(|until| until > 0)
                    && !guild_rollback_checked
                {
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_guild_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected guild admission rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_guild_admission")
                        .unwrap();
                    assert_eq!(
                        store.characters("tcp_account").unwrap()[0],
                        row,
                        "expired guild bag removal rolled back"
                    );
                    assert_eq!(
                        store.world_globals().unwrap(),
                        before,
                        "guild contribution and ledgers rolled back"
                    );
                    assert_eq!(store.native_document("auction-mailbox").unwrap(), mailbox);
                    guild_rollback_checked = true;
                }
                if operation["AppearanceVariant"].as_i64() == Some(6)
                    && !appearance_rollback_checked
                {
                    assert_ne!(
                        dof100_native_host::avatar_inventory::AvatarOptionCatalog::pinned()
                            .unwrap()
                            .normalize(&row)
                            .unwrap()
                            .state()
                            .unwrap(),
                        row.state().unwrap(),
                        "original zero option needs repair"
                    );
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_avatar_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected avatar normalization rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_avatar_admission")
                        .unwrap();
                    assert_eq!(store.characters("tcp_account").unwrap()[0], row);
                    assert_eq!(store.world_globals().unwrap(), before);
                    assert_eq!(store.native_document("auction-mailbox").unwrap(), mailbox);
                    appearance_rollback_checked = true;
                }
                if operation["CraftVariant"].as_i64() == Some(22) && !craft_rollback_checked {
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_craft_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected crafted character admission rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_craft_admission")
                        .unwrap();
                    assert_eq!(
                        store.characters("tcp_account").unwrap()[0],
                        row,
                        "stored craft, fusion, seal and appearance preserved"
                    );
                    assert_eq!(store.world_globals().unwrap(), before);
                    assert_eq!(store.native_document("auction-mailbox").unwrap(), mailbox);
                    craft_rollback_checked = true;
                }
                let cargo_rollback = operation["PersonalCargoVariant"].as_i64() == Some(15)
                    || operation["AccountCargoVariant"].as_i64() == Some(15);
                if cargo_rollback {
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_cargo_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected cargo with avatar repair rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_cargo_admission")
                        .unwrap();
                    assert_eq!(
                        store.characters("tcp_account").unwrap()[0],
                        row,
                        "personal cargo and gear kept after world update failed"
                    );
                    assert_eq!(
                        store.world_globals().unwrap(),
                        before,
                        "account cargo, capacity and all account state kept on rollback"
                    );
                    assert_eq!(store.native_document("auction-mailbox").unwrap(), mailbox);
                    cargo_rollback_checks += 1;
                }
                history_cases += 1;
                if operation["MedalRuneVariant"].as_i64() == Some(9) {
                    let before = store.world_globals().unwrap();
                    let mailbox = store.native_document("auction-mailbox").unwrap();
                    sql.query_drop("CREATE TRIGGER reject_medal_admission BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected medal migration rollback'").unwrap();
                    assert!(matches!(
                        store.prepare_ordinary_town_entry(
                            &row,
                            (clock.0.load(Ordering::SeqCst) / 1000) as i64,
                            true,
                            false
                        ),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER reject_medal_admission")
                        .unwrap();
                    assert_eq!(store.characters("tcp_account").unwrap()[0], row);
                    assert_eq!(store.world_globals().unwrap(), before);
                    assert_eq!(store.native_document("auction-mailbox").unwrap(), mailbox);
                    medal_rollback_checked = true;
                }
            }
            "native-check" => {
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let actual = store.characters("tcp_account").unwrap();
                assert_eq!(actual.len(), 1);
                assert_eq!(
                    actual[0].state().unwrap(),
                    expected.state().unwrap(),
                    "durable history checkpoint level {}",
                    expected.level
                );
                history_checks += 1;
                for (index, key) in [
                    "PersonalCargoVariant",
                    "AccountCargoVariant",
                    "BagPeriodVariant",
                ]
                .iter()
                .enumerate()
                {
                    if operation[*key].as_i64().is_some_and(|v| v >= 0) {
                        cargo_checks[index] += 1;
                    }
                }
                for (index, key) in ["PremiumVariant", "SocialVariant", "TutorialVariant"]
                    .iter()
                    .enumerate()
                {
                    if operation[*key].as_i64().is_some_and(|v| v >= 0) {
                        account_entry_checks[index] += 1;
                    }
                }
                for key in [
                    "AccountCargoItems",
                    "AccountCargoCapacity",
                    "PremiumExpirations",
                    "PcRoomClaims",
                    "SocialAccounts",
                    "AccountTutorialFlags",
                ] {
                    assert_eq!(
                        store.world_globals().unwrap().get(key),
                        operation["World"]["Globals"].get(key),
                        "complete shared cargo checkpoint {key}"
                    );
                }
                if operation["MedalRuneVariant"]
                    .as_i64()
                    .is_some_and(|v| v >= 0)
                {
                    medal_rune_checks += 1;
                }
                if operation["CraftVariant"].as_i64().is_some_and(|v| v >= 0) {
                    craft_checks += 1;
                }
                if operation["AppearanceVariant"]
                    .as_i64()
                    .is_some_and(|v| v >= 0)
                {
                    appearance_checks += 1;
                }
                assert_eq!(
                    store.world_globals().unwrap().get("Guilds"),
                    operation["World"]["Globals"].get("Guilds"),
                    "durable guild entry checkpoint"
                );
                let documents = operation["Documents"].as_array().unwrap();
                let count: u64 = sql
                    .query_first("SELECT COUNT(*) FROM cn100_documents")
                    .unwrap()
                    .unwrap();
                assert_eq!(count, documents.len() as u64);
                for document in documents {
                    compare_mail_document(
                        store
                            .native_document(document["Key"].as_str().unwrap())
                            .unwrap()
                            .unwrap(),
                        &document["Payload"],
                    );
                    if document["Payload"]["Festivals"]
                        .get("tcp_account")
                        .is_some()
                    {
                        festival_checks += 1;
                    }
                }
            }
            "http" => assert_eq!(
                http(town_auth_address, &decode(&operation["Body"])),
                decode(&operation["Response"])
            ),
            "connect" => {
                let stream = TcpStream::connect(town_address).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                stream.set_nodelay(true).unwrap();
                connection = Some(stream);
                for expected in operation["Responses"].as_array().unwrap() {
                    assert_eq!(response(connection.as_mut().unwrap()), decode(expected));
                    town_compared += 1;
                }
            }
            "send" | "exchange" => {
                let stream = connection.as_mut().unwrap();
                for chunk in decode(&operation["Request"]).chunks(3) {
                    stream.write_all(chunk).unwrap();
                }
                if let Some(frames) = operation["Responses"].as_array() {
                    for (index, frame) in frames.iter().enumerate() {
                        compare_entry_frame(
                            response(stream),
                            decode(frame),
                            &format!("TCP step {step} frame {index}"),
                        );
                        town_compared += 1;
                    }
                }
            }
            "competing" => {
                let mut duplicate: Option<TcpStream> = None;
                for operation in operation["Operations"].as_array().unwrap() {
                    clock
                        .0
                        .store(operation["Now"].as_u64().unwrap(), Ordering::SeqCst);
                    match operation["Kind"].as_str().unwrap() {
                        "http" => assert_eq!(
                            http(town_auth_address, &decode(&operation["Body"])),
                            decode(&operation["Response"])
                        ),
                        "connect" => {
                            let stream = TcpStream::connect(town_address).unwrap();
                            stream
                                .set_read_timeout(Some(Duration::from_secs(10)))
                                .unwrap();
                            stream.set_nodelay(true).unwrap();
                            duplicate = Some(stream);
                            for expected in operation["Responses"].as_array().unwrap() {
                                assert_eq!(response(duplicate.as_mut().unwrap()), decode(expected));
                                town_compared += 1;
                            }
                        }
                        "send" | "exchange" => {
                            let stream = duplicate.as_mut().unwrap();
                            for chunk in decode(&operation["Request"]).chunks(3) {
                                stream.write_all(chunk).unwrap();
                            }
                            if let Some(frames) = operation["Responses"].as_array() {
                                for frame in frames {
                                    compare_entry_frame(
                                        response(stream),
                                        decode(frame),
                                        "competing native connection",
                                    );
                                    town_compared += 1;
                                }
                            }
                        }
                        "eof" => {
                            assert_eq!(
                                duplicate.as_mut().unwrap().read(&mut [0]).unwrap(),
                                0,
                                "already-online character closes the competing connection"
                            );
                            competing_rejected = true;
                        }
                        kind => panic!("unknown competing operation {kind}"),
                    }
                }
            }
            kind => panic!("unknown town operation {kind}"),
        }
    }
    drop(connection);
    town_game.stop();
    town_auth.stop();
    assert!(
        competing_rejected,
        "actual source competing-character case executed"
    );
    assert_eq!(
        history_cases, expected_histories,
        "old native records actually selected over TCP"
    );
    assert_eq!(
        history_checks, expected_histories,
        "each existing character state was committed before exit"
    );
    assert!(
        mail_rollback_checked,
        "level100 mail and character transaction rollback executed"
    );
    assert!(
        grave_rollback_checked,
        "actual grave debt and mail rollback executed"
    );
    assert_eq!(
        festival_checks,
        expected_histories - 8,
        "all shared activity entry checkpoints executed"
    );
    println!(
        "NATIVE_FESTIVAL_TRANSACTION_PASS cases=7 period=current,past,future debt=owed,repeat,empty,other-owner rollback=actual state=durable"
    );
    println!(
        "NATIVE_LEVEL100_MAIL_TRANSACTION_PASS rollback=actual receipt=atomic cases=new,repeat,repair,legacy,deleted"
    );
    assert!(guild_rollback_checked);
    println!(
        "NATIVE_GUILD_TRANSACTION_PASS rollback=actual contribution=atomic expiry=atomic checkpoints=14"
    );
    assert!(appearance_rollback_checked);
    assert_eq!(appearance_checks, 20);
    println!(
        "NATIVE_APPEARANCE_TRANSACTION_PASS cases=20 repair=atomic rollback=actual preserved=expiry,dye,pet,seal checkpoints=durable"
    );
    assert_eq!(craft_checks, 33);
    assert_eq!(medal_rune_checks, 16);
    assert_eq!(cargo_checks, [16, 16, 8]);
    assert_eq!(account_entry_checks, [16, 16, 16]);
    println!(
        "NATIVE_ACCOUNT_ENTRY_TRANSACTION_PASS premium=16 social=16 tutorial=16 flags=durable readiness=preserved owner=isolated"
    );
    assert_eq!(cargo_rollback_checks, 2);
    println!(
        "NATIVE_CARGO_ENTRY_TRANSACTION_PASS personal=16 account=16 bag-period=8 rollback=actual,actual shared-owner=isolated attributes=preserved reentry=durable"
    );
    assert!(medal_rollback_checked);
    println!(
        "NATIVE_MEDAL_RUNE_TRANSACTION_PASS cases=16 migration=atomic rollback=actual hidden=preserved reentry=durable"
    );
    assert!(craft_rollback_checked);
    println!(
        "NATIVE_CRAFT_ENTRY_TRANSACTION_PASS cases=33 rollback=actual growth=hidden-not-deleted fusion=preserved legacy=preserved checkpoints=durable"
    );
    assert!(
        town_compared >= 250,
        "both complete native entries and readiness executed"
    );
    let mut rust_globals = store.world_globals().unwrap();
    let mut source_globals = town["After"]["Globals"].clone();
    for globals in [&mut rust_globals, &mut source_globals] {
        let team = &mut globals["AdventureAccounts"]["tcp_account"];
        for key in ["AradState", "ChallengeState"] {
            if let Some(raw) = team[key].as_str().filter(|s| !s.is_empty()) {
                team[key] = serde_json::from_str(raw).unwrap();
            }
        }
    }
    assert_eq!(
        rust_globals, source_globals,
        "durable complete native town state"
    );
    let final_role: CharacterRecord = serde_json::from_value(town["FinalRole"].clone()).unwrap();
    let final_rows = store.characters("tcp_account").unwrap();
    assert_eq!(final_rows.len(), 1);
    assert_eq!(
        final_rows[0].state().unwrap(),
        final_role.state().unwrap(),
        "reconciled existing character state"
    );
    println!(
        "NATIVE_TCP_TOWN_CSHARP_PASS frames={town_compared} entries={entry_count} personal-cargo=16 account-cargo=16 bag-period=8 history=2,50,99,100 guild=14 appearance=20 craft=33 medal-rune=16 upgrade,amplify,enchant,emblem,fusion,growth,legacy readiness=valid,empty,repeated roster-return=true competing=reject durable=true"
    );
    println!(
        "NATIVE_TCP_CSHARP_MYSQL_PASS frames={compared} http=real early-roster=deferred create=durable replay=rejected stream=fragmented"
    );
}
