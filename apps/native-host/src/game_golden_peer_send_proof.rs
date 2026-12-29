use crate::online_delivery::source_transport_fixture as fault_injector;
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[path = "../tests/support/observed_arad.rs"]
mod observed_arad;

struct Clock {
    now: AtomicU64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut packet = vec![0; size];
    packet[..16].copy_from_slice(&head);
    stream.read_exact(&mut packet[16..])?;
    Ok(packet)
}
fn silence(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(350)))
        .unwrap();
    let error = frame(stream).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}
fn until_barrier(stream: &mut TcpStream, selected: bool) -> Vec<Vec<u8>> {
    let mut frames = vec![];
    loop {
        let packet = frame(stream).expect("actual read-only C637 completion barrier");
        if packet[0] == 1 && u16::from_le_bytes(packet[1..3].try_into().unwrap()) == 637 {
            let expected: &[u8] = if selected { &[0, 1, 0] } else { &[1, 0] };
            assert_eq!(&packet[16..], expected, "source C637 selected/roster ACK");
            break;
        }
        frames.push(packet);
    }
    silence(stream);
    frames
}
fn until_closed(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut packets = vec![];
    loop {
        match frame(stream) {
            Ok(packet) => packets.push(packet),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionAborted
                ) =>
            {
                break;
            }
            Err(error) => panic!("peer actual write cut close: {error}"),
        }
    }
    packets
}
fn install(sql: &mut Conn, checkpoint: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in checkpoint["Accounts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, raw) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    for document in checkpoint["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)", params! {"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"]
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(rows.len(), expected["Rows"].as_array().unwrap().len());
    for (actual, expected) in rows.into_iter().zip(expected["Rows"].as_array().unwrap()) {
        let mut actual: CharacterRecord = serde_json::from_str(&actual).unwrap();
        let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "complete physical state"
        );
        if actual.state_json != expected.state_json {
            println!(
                "GOLDEN_PEER_RAW_DIAGNOSTIC slot={} literalNonAscii={} sourceLiteralNonAscii={} literalPlus={} sourceLiteralPlus={}",
                actual.slot,
                actual.state_json.contains("旧视图"),
                expected.state_json.contains("旧视图"),
                actual.state_json.contains("keep+"),
                expected.state_json.contains("keep+")
            );
        }
        assert_eq!(
            actual.state_json, expected.state_json,
            "physical raw Source encoding"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "complete role metadata");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(
        accounts
            .into_iter()
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
            .collect::<Vec<_>>(),
        *expected["Accounts"].as_array().unwrap()
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        expected["Documents"].as_array().unwrap().len()
    );
    for ((key, revision, payload), expected) in documents
        .into_iter()
        .zip(expected["Documents"].as_array().unwrap())
    {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            expected["Payload"]
        );
    }
}

#[path = "../tests/support/entry_frame.rs"]
mod entry_frame;

fn compare_frames(actual: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "all frames per recipient {label}"
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        entry_frame::compare_entry_frame(
            actual.clone(),
            bytes(expected),
            &format!("{label}/{index}"),
        );
    }
}
#[test]
#[ignore = "fd72 original HandleAsync two real TCP clients versus Native complete shared profiles and retained actor view"]
fn actual_fd72_golden_capsule_peer_send_failure_host_prefix() {
    let raw = std::fs::read(std::env::var("CSHARP_GOLDEN_CAPSULE_PEERS_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 536_870_912);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        source["SourceTransport"],
        "GameServer.HandleAsync actual loopback TCP"
    );
    assert_eq!(source["Connections"].as_array().unwrap().len(), 2);
    // The first immutable schema-1 Town fixture predates this optional flag.
    // A present non-boolean flag is still a malformed fixture.
    let dungeon = source
        .get("RecipientDungeon")
        .is_some_and(|value| value.as_bool().unwrap());
    let progress_only = source
        .get("ProgressOnly")
        .is_some_and(|value| value.as_bool().unwrap());
    assert!(!dungeon);
    let failed = u16::try_from(source["SendFault"].as_u64().unwrap()).unwrap();
    assert!(matches!(failed, 1331 | 1878 | 2 | 1337));
    let commands = 4;
    assert_eq!(source["Steps"].as_array().unwrap().len(), commands);
    let owner = std::env::var("RUST_GOLDEN_CAPSULE_ACCOUNT").unwrap() + "_peers";
    assert_eq!(source["Owner"], owner);
    let database = std::env::var("RUST_GOLDEN_CAPSULE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_golden_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_GOLDEN_CAPSULE_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login = std::env::var("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48 && login.len() == 48);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    install(&mut sql, &source["Initial"]);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(source["Connections"][0]["NowMillis"].as_u64().unwrap()),
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &source["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut clients = vec![];
    for setup in source["Connections"].as_array().unwrap() {
        let index = setup["Client"].as_u64().unwrap() as usize;
        assert_eq!(index, clients.len());
        let now = setup["NowMillis"].as_u64().unwrap();
        clock.now.store(now, Ordering::SeqCst);
        checkpoint(&mut sql, &setup["Before"]);
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &serde_json::json!({"account":owner,"password":login,"mac":setup["Mac"]})
                )
                .unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        checkpoint(&mut sql, &setup["AfterLogin"]);
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        entry_frame::compare_entry_frame(
            frame(&mut stream).unwrap(),
            bytes(&setup["Welcome"]),
            &format!("welcome-{index}"),
        );
        client(
            &mut stream,
            585,
            &[
                vec![0; 8],
                setup["Mac"].as_str().unwrap().as_bytes().to_vec(),
            ]
            .concat(),
        );
        client(&mut stream, 8, &[]);
        client(&mut stream, 637, &[]);
        let actual = until_barrier(&mut stream, false);
        compare_frames(&actual, &setup["Frames"], &format!("roster-{index}"));
        checkpoint(&mut sql, &setup["After"]);
        clients.push(stream);
    }
    let mut selected = [false, false];
    let mut total = 0;
    let mut shared_actor = 0;
    let mut shared_skills = 0;
    let mut retired = false;
    struct ResetCut;
    impl Drop for ResetCut {
        fn drop(&mut self) {
            fault_injector::reset();
        }
    }
    let _reset = ResetCut;
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        println!("GOLDEN_CAPSULE_PEER_TCP_CASE {name}");
        clock
            .now
            .store(step["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        checkpoint(&mut sql, &step["Before"]);
        if step["CommandBefore"] != step["Before"] {
            install(&mut sql, &step["CommandBefore"]);
        }
        checkpoint(&mut sql, &step["CommandBefore"]);
        let active = step["Client"].as_u64().unwrap() as usize;
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        if opcode == 4 {
            selected[active] = true;
        } else if opcode == 7 {
            selected[active] = false;
        }
        let fault_step = step["Name"]
            .as_str()
            .unwrap()
            .starts_with("capsule-shares-");
        if fault_step {
            let prefix = step["Frames"][1].as_array().unwrap().len();
            fault_injector::arm(
                clients[1].local_addr().unwrap(),
                prefix,
                dof100_wire::MessageKey {
                    class: 0,
                    opcode: failed,
                },
                false,
            );
        }
        client(&mut clients[active], opcode, &bytes(&step["Body"]));
        client(&mut clients[active], 637, &[]);
        let own = until_barrier(&mut clients[active], selected[active]);
        let other = 1 - active;
        let shared = if fault_step {
            let received = until_closed(&mut clients[other]);
            let (_, attempted, observed) = fault_injector::finish_with_adventure();
            entry_frame::compare_entry_frame(
                attempted,
                bytes(&source["FaultFrame"]),
                "actual peer failed write",
            );
            let cache = observed.expect("actual shared send cache adopted before failed OS write");
            let original = &source["FaultView"];
            assert_eq!(
                u64::from(cache.owner),
                original["AdventureOwner"].as_u64().unwrap()
            );
            assert_eq!(
                i64::from(cache.day),
                original["AdventureDay"].as_i64().unwrap()
            );
            assert_eq!(
                serde_json::to_value(&cache.progress).unwrap(),
                original["Adventure"]
            );
            assert_eq!(cache.challenges, bytes(&original["Challenge1763"]));
            assert_eq!(
                u64::from(cache.mastery_level),
                original["ChallengeMasteryLevel"].as_u64().unwrap()
            );
            assert_eq!(
                cache.last_mastery_experience,
                original["LastMasteryExperience"].as_u64().unwrap()
            );
            assert_eq!(
                cache.challenge_award_pending,
                original["ChallengeAwardPending"].as_bool().unwrap()
            );
            assert_eq!(
                cache.last_challenge_state,
                original["LastChallengeState"].as_str().unwrap()
            );
            assert_eq!(server.peer_delivery_failures(), 1);
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while server
                .test_services
                .peer_endpoints
                .lock()
                .unwrap()
                .contains_key(&2)
            {
                assert!(
                    std::time::Instant::now() < deadline,
                    "failed recipient handler must release its online binding"
                );
                std::thread::yield_now();
            }
            retired = true;
            received
        } else if retired {
            vec![]
        } else {
            client(&mut clients[other], 637, &[]);
            until_barrier(&mut clients[other], selected[other])
        };
        compare_frames(&own, &step["Frames"][active], &format!("{name}/origin"));
        compare_frames(&shared, &step["Frames"][other], &format!("{name}/other"));
        if name == "capsule-shares-level-using-old-recipient" && !fault_step {
            shared_actor = shared
                .iter()
                .filter(|frame| {
                    frame[0] == 0
                        && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 2
                        && frame[16] == 1
                })
                .count();
            shared_skills = shared
                .iter()
                .filter(|frame| {
                    frame[0] == 0 && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 1878
                })
                .count();
            let source_old: CharacterRecord =
                serde_json::from_value(step["ViewsBefore"][1]["Selected"].clone()).unwrap();
            let source_after: CharacterRecord =
                serde_json::from_value(step["ViewsAfter"][1]["Selected"].clone()).unwrap();
            assert_eq!(
                source_old, source_after,
                "shared profile never adopts a fresh recipient role"
            );
            let sql_rows = step["After"]["Rows"].as_array().unwrap();
            let physical: CharacterRecord = serde_json::from_value(
                sql_rows
                    .iter()
                    .find(|row| row["Id"].as_u64() == Some(u64::from(source_after.id)))
                    .unwrap()
                    .clone(),
            )
            .unwrap();
            assert_ne!(
                source_after.state().unwrap()["equipment"],
                physical.state().unwrap()["equipment"],
                "source actor witness actually differs from durable current equipment"
            );
        }
        if name == "capsule-shares-only-progress-at-cap" && !fault_step {
            assert!(progress_only);
            assert_eq!(shared.len(), 1);
            assert_eq!(
                u16::from_le_bytes(shared[0][1..3].try_into().unwrap()),
                1337
            );
            assert_eq!(step["ViewsBefore"][1]["Adventure"]["Level"], 40);
            assert_eq!(step["ViewsAfter"][1]["Adventure"]["Level"], 40);
            assert_ne!(
                step["ViewsBefore"][1]["Adventure"]["PointUnits"],
                step["ViewsAfter"][1]["Adventure"]["PointUnits"]
            );
            assert_eq!(
                step["ViewsBefore"][1]["Selected"],
                step["ViewsAfter"][1]["Selected"]
            );
        }
        if name == "retired-recipient-receives-nothing" {
            assert!(
                shared.is_empty(),
                "deselected endpoint has no publication authority"
            );
        }
        total += own.len() + shared.len();
        checkpoint(&mut sql, &step["After"]);
    }
    assert_eq!(shared_actor, 0);
    assert_eq!(shared_skills, 0);
    assert!(retired);
    drop(clients);
    server.stop();
    checkpoint(&mut sql, &source["AfterClose"]);
    println!(
        "NATIVE_GOLDEN_CAPSULE_PEER_SEND_PASS connections=2 commands=4 opcode={failed} retired=1 originAlive=1 frames={total}"
    );
}
