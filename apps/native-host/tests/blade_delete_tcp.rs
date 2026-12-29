use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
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

#[path = "support/entry_frame.rs"]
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
fn conversion_clock(before: &Value, after: &Value, start: u64, end: u64) -> u64 {
    let changed = after["Rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|raw| {
            let state: Value = serde_json::from_str(raw["StateJson"].as_str().unwrap()).unwrap();
            let at = state["blade_song"]["converted_at"].as_u64()?;
            let previous = before["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["Id"] == raw["Id"])?;
            let old: Value = serde_json::from_str(previous["StateJson"].as_str().unwrap()).unwrap();
            (old["blade_song"]["converted_at"].as_u64() != Some(at)).then_some(at)
        })
        .collect::<Vec<_>>();
    let Some(&at) = changed.first() else {
        return start;
    };
    assert!(
        changed.iter().all(|value| *value == at),
        "original short conversion loop must have one observed clock second"
    );
    assert!((start / 1000..=end / 1000).contains(&at));
    start.max(at * 1000)
}

#[test]
#[ignore = "original fd72 CharacterList C6 versus actual Native TCP, complete physical state and source roster suffix"]
fn actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state() {
    let raw = std::fs::read(std::env::var("CSHARP_BLADE_DELETE_NETWORK_JSON").unwrap()).unwrap();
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
    assert_eq!(source["Activity"], "factory-master-off");
    let registered_closed = source
        .get("RegisteredClosed")
        .is_some_and(|v| v.as_bool().unwrap());
    assert_eq!(
        source["AccountGrowthRegistration"],
        if registered_closed {
            "original-enrolled-then-master-off"
        } else {
            "absent"
        }
    );
    if registered_closed {
        assert_eq!(source["Preparation"]["EnrollmentAcknowledged"], true);
        assert_eq!(source["Preparation"]["OpenDeleteRejected"], true);
        assert_eq!(source["Preparation"]["EnrollmentOpcode"], 681);
        assert_eq!(source["Preparation"]["ClosedMaster"], false);
        assert_eq!(
            bytes(&source["Preparation"]["EnrollmentBody"]),
            [368u32, 1, 0, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        );
    }
    let failure = source
        .get("ConversionFailure")
        .is_some_and(|v| v.as_bool().unwrap());
    let delete_failure = source
        .get("DeleteFailure")
        .is_some_and(|v| v.as_bool().unwrap());
    let steps = source["Steps"].as_array().unwrap();
    assert_eq!(
        steps.len(),
        if registered_closed {
            3
        } else if delete_failure {
            2
        } else if failure {
            5
        } else {
            33
        }
    );
    let owner = std::env::var("RUST_GOLDEN_CAPSULE_ACCOUNT").unwrap() + "_delete";
    assert_eq!(source["Owner"], owner);
    if registered_closed {
        assert_eq!(
            source["Initial"]["Globals"]["BladeSong"][&owner]["CharId"],
            steps[0]["Id"]
        );
        assert!(!source["Initial"]["Globals"]["BladeSong"][&owner].is_null());
    }
    let db = std::env::var("RUST_GOLDEN_CAPSULE_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_golden_rust_")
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
                &db,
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
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    install(&mut sql, &source["Initial"]);
    let setup = &source["Setup"];
    let clock = Arc::new(Clock {
        now: AtomicU64::new(setup["NowMillis"].as_u64().unwrap()),
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login,"mac":setup["Mac"]})
            )
            .unwrap(),
            setup["NowMillis"].as_u64().unwrap()
        )
        .unwrap()
        .status,
        200
    );
    checkpoint(&mut sql, &setup["AfterLogin"]);
    if failure {
        let id = u16::try_from(source["ConversionFailureId"].as_u64().unwrap()).unwrap();
        sql.query_drop("CREATE TABLE blade_delete_save_audit(n INT NOT NULL) ENGINE=MEMORY")
            .unwrap();
        sql.query_drop("INSERT INTO blade_delete_save_audit VALUES(0)")
            .unwrap();
        sql.query_drop(format!("CREATE TRIGGER blade_delete_save_guard BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={id} THEN UPDATE blade_delete_save_audit SET n=n+1;SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated conversion';END IF;END")).unwrap();
    }
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    entry_frame::compare_entry_frame(
        frame(&mut stream).unwrap(),
        bytes(&setup["Welcome"]),
        "deletion welcome",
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
    clock.now.store(
        conversion_clock(
            &setup["AfterLogin"],
            &setup["After"],
            setup["RosterMillis"].as_u64().unwrap(),
            setup["AfterMillis"].as_u64().unwrap(),
        ),
        Ordering::SeqCst,
    );
    client(&mut stream, 8, &[]);
    client(&mut stream, 637, &[]);
    compare_frames(
        &until_barrier(&mut stream, false),
        &setup["Frames"],
        "original deletion roster",
    );
    checkpoint(&mut sql, &setup["After"]);
    if failure {
        let hits: Option<u32> = sql
            .query_first("SELECT n FROM blade_delete_save_audit")
            .unwrap();
        assert_eq!(hits, Some(1));
        assert_eq!(setup["ConversionFailureHits"], 1);
        sql.query_drop("DROP TRIGGER blade_delete_save_guard")
            .unwrap();
        sql.query_drop("DROP TABLE blade_delete_save_audit")
            .unwrap();
    }
    let mut frames = 0;
    let mut saved = 0;
    for (index, step) in steps.iter().enumerate() {
        let label = step["Name"].as_str().unwrap();
        println!("BLADE_DELETE_TCP_CASE {label}");
        if delete_failure && index == 1 {
            let next = &source["Reconnect"];
            checkpoint(&mut sql, &next["Before"]);
            clock
                .now
                .store(next["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
            assert_eq!(
                auth.login(
                    &serde_json::to_vec(
                        &serde_json::json!({"account":owner,"password":login,"mac":next["Mac"]})
                    )
                    .unwrap(),
                    next["NowMillis"].as_u64().unwrap()
                )
                .unwrap()
                .status,
                200
            );
            checkpoint(&mut sql, &next["AfterLogin"]);
            stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(20)))
                .unwrap();
            entry_frame::compare_entry_frame(
                frame(&mut stream).unwrap(),
                bytes(&next["Welcome"]),
                "delete reconnect welcome",
            );
            client(
                &mut stream,
                585,
                &[
                    vec![0; 8],
                    next["Mac"].as_str().unwrap().as_bytes().to_vec(),
                ]
                .concat(),
            );
            client(&mut stream, 8, &[]);
            client(&mut stream, 637, &[]);
            compare_frames(
                &until_barrier(&mut stream, false),
                &next["Frames"],
                "original delete reconnect roster",
            );
            checkpoint(&mut sql, &next["After"]);
        }
        clock.now.store(
            conversion_clock(
                &step["CommandBefore"],
                &step["After"],
                step["NowMillis"].as_u64().unwrap(),
                step["AfterMillis"].as_u64().unwrap(),
            ),
            Ordering::SeqCst,
        );
        checkpoint(&mut sql, &step["Before"]);
        if step["CommandBefore"] != step["Before"] {
            install(&mut sql, &step["CommandBefore"]);
        }
        checkpoint(&mut sql, &step["CommandBefore"]);
        if delete_failure && step.get("Closed").is_some_and(|v| v.as_bool().unwrap()) {
            sql.query_drop("CREATE TRIGGER blade_delete_world_guard BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated delete rollback'").unwrap();
            client(&mut stream, 6, &bytes(&step["Body"]));
            match frame(&mut stream) {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::ConnectionAborted
                    ) => {}
                Ok(packet) => panic!(
                    "original deletion SQL failure closes without ACK: class={} opcode={} length={}",
                    packet[0],
                    u16::from_le_bytes(packet[1..3].try_into().unwrap()),
                    packet.len()
                ),
                Err(error) => panic!("original deletion storage close: {:?}", error.kind()),
            }
            assert!(step["Frames"].as_array().unwrap().is_empty());
            checkpoint(&mut sql, &step["After"]);
            sql.query_drop("DROP TRIGGER blade_delete_world_guard")
                .unwrap();
            continue;
        }
        client(&mut stream, 6, &bytes(&step["Body"]));
        client(&mut stream, 637, &[]);
        let actual = until_barrier(&mut stream, false);
        compare_frames(&actual, &step["Frames"], label);
        checkpoint(&mut sql, &step["After"]);
        if registered_closed {
            assert_eq!(
                step["After"]["Globals"]["BladeSong"], source["Initial"]["Globals"]["BladeSong"],
                "original closed deletion retains the historical enrollment record"
            );
        }
        if step["Allowed"].as_bool().unwrap() {
            saved += 1;
        }
        frames += actual.len();
    }
    assert_eq!(
        saved,
        if registered_closed || delete_failure {
            1
        } else if failure {
            2
        } else {
            10
        }
    );
    drop(stream);
    server.stop();
    checkpoint(&mut sql, &source["AfterClose"]);
    if registered_closed {
        println!(
            "NATIVE_FD72_BLADE_DELETE_REGISTERED_OFF_PASS commands=3 enrollment=source681 closedSaved=1 frames={frames} fullPhysical=true"
        );
    } else if delete_failure {
        println!(
            "NATIVE_FD72_BLADE_DELETE_STORAGE_PASS commands=2 rollback=1 noAck=1 reconnect=1 saved=1 frames={frames} fullPhysical=true"
        );
    } else if failure {
        println!(
            "NATIVE_FD72_BLADE_DELETE_SAVE_FAILURE_PASS variants=2 commands=5 saved=2 conversions=2 faultHits=1 frames={frames} fullPhysical=true"
        );
    } else {
        println!(
            "NATIVE_FD72_BLADE_DELETE_TCP_PASS variants=16 commands=33 saved=10 conversions=5 frames={frames} fullPhysical=true"
        );
    }
}
