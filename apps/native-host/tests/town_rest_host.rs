#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
#[path = "support/entry_frame.rs"]
mod entry_frame;

struct Clock {
    unix: AtomicU64,
    tick: AtomicI64,
    wall_reads: AtomicU64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        self.wall_reads.fetch_add(1, Ordering::SeqCst);
        Ok(self.unix.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
impl Clock {
    // After the last C637 response the next wall-clock read is the host's
    // idle-loop boundary, after its common post dispatch. If it already got
    // there, a subsequent bounded idle peek reaches that boundary again.
    fn await_post_dispatch(&self) {
        let before = self.wall_reads.load(Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.wall_reads.load(Ordering::SeqCst) == before {
            assert!(
                Instant::now() < deadline,
                "host reached post dispatch idle boundary"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
fn frame(stream: &mut TcpStream, sequence: &mut u16) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let size = i32::from_le_bytes(head[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut bytes = vec![0; size as usize];
    bytes[..16].copy_from_slice(&head);
    stream.read_exact(&mut bytes[16..]).unwrap();
    if bytes[15] == 1 {
        assert_eq!(&bytes[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
    } else {
        assert_eq!(
            u16::from_le_bytes(bytes[11..13].try_into().unwrap()),
            *sequence
        );
        *sequence = sequence.wrapping_add(1);
        assert_eq!(
            dof100_wire::checksum(&bytes[11..]),
            u32::from_le_bytes(bytes[7..11].try_into().unwrap())
        );
    }
    bytes
}
fn compare(actual: Vec<u8>, mut expected: Vec<u8>, name: &str) {
    // Fixture sessions start their own server sequence; the real TCP stream
    // checks its continuous sequence independently above, including C637.
    if expected[15] != 1 {
        expected[11..13].copy_from_slice(&actual[11..13]);
        let checksum = dof100_wire::checksum(&expected[11..]);
        expected[7..11].copy_from_slice(&checksum.to_le_bytes());
    }
    entry_frame::compare_entry_frame(actual, expected, name);
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn rows(sql: &mut Conn, owner: &str) -> Vec<CharacterRecord> {
    let values:Vec<String>=sql.exec("SELECT snapshot_json FROM cn100_characters WHERE account_id=:owner ORDER BY slot_value,character_id",params!{"owner"=>owner}).unwrap();
    values
        .into_iter()
        .map(|value| serde_json::from_str(&value).unwrap())
        .collect()
}
fn same_rows(actual: Vec<CharacterRecord>, expected: &Value, name: &str) {
    let expected: Vec<CharacterRecord> = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(actual.len(), expected.len(), "owner roster {name}");
    for (actual, mut expected) in actual.into_iter().zip(expected) {
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "full physical state {name}"
        );
        expected.state_json = actual.state_json.clone();
        assert_eq!(actual, expected, "full physical metadata {name}");
    }
}
fn documents(sql: &mut Conn) -> Value {
    let rows: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Value::Array(rows.into_iter().map(|(key,revision,payload)|json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap()})).collect())
}
fn world(mut value: Value) -> Value {
    if let Some(accounts) = value
        .get_mut("AdventureAccounts")
        .and_then(Value::as_object_mut)
    {
        for account in accounts.values_mut() {
            for key in ["AradState", "ChallengeState"] {
                if let Some(text) = account.get(key).and_then(Value::as_str)
                    && let Ok(parsed) = serde_json::from_str::<Value>(text)
                {
                    account[key] = parsed;
                }
            }
        }
    }
    value
}

#[test]
#[ignore = "actual original TCP rest selection recovery roster and read-only/failure boundaries; GitHub Actions only"]
fn actual_csharp_town_rest_host_tcp_selection_payment_zero_and_failed_roster_leave() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TownRestHost"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let database = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_rest_rust_")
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
        Err(e) => panic!("rest TCP schema {e}"),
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
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let (mut commands, mut compared, mut paid, mut zero, mut failed) = (0, 0, 0, 0, 0);
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        let owner = case["Account"].as_str().unwrap();
        assert_eq!(account.id, owner);
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",params!{"owner"=>owner,"row"=>serde_json::to_string(&account).unwrap()}).unwrap();
        let initial: Vec<CharacterRecord> =
            serde_json::from_value(case["InitialRows"].clone()).unwrap();
        for (index, row) in initial.iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>index as i32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["InitialWorld"]["Revision"].as_i64().unwrap(),"globals"=>case["InitialWorld"]["Globals"].to_string()}).unwrap();
        for document in case["InitialDocuments"].as_array().unwrap() {
            sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
        }
        let steps = case["Steps"].as_array().unwrap();
        let clock = Arc::new(Clock {
            unix: AtomicU64::new(steps[0]["Now"].as_u64().unwrap()),
            tick: AtomicI64::new(1000),
            wall_reads: AtomicU64::new(0),
        });
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})
                )
                .unwrap(),
                clock.unix.load(Ordering::SeqCst)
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
            clock.clone(),
        )
        .unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        stream.set_nodelay(true).unwrap();
        let mut sequence = 0;
        compare(
            frame(&mut stream, &mut sequence),
            decode(&case["Welcome"]),
            name,
        );
        compared += 1;
        for step in steps {
            same_rows(rows(&mut sql, owner), &step["BeforeRows"], name);
            assert_eq!(
                world(store.world_globals().unwrap()),
                world(step["BeforeWorld"]["Globals"].clone()),
                "entire before world {name}"
            );
            assert_eq!(documents(&mut sql), step["BeforeDocuments"]);
            clock
                .unix
                .store(step["Now"].as_u64().unwrap(), Ordering::SeqCst);
            clock
                .tick
                .fetch_add(step["TrustedAdvance"].as_i64().unwrap(), Ordering::SeqCst);
            let failure = step["LeaveFailure"].as_bool().unwrap();
            if failure {
                sql.query_drop("CREATE TRIGGER rest_tcp_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust TCP leave rest rejected'").unwrap();
                failed += 1;
            }
            for request in step["Requests"].as_array().unwrap() {
                stream.write_all(&decode(request)).unwrap();
            }
            for expected in step["Frames"].as_array().unwrap() {
                compare(frame(&mut stream, &mut sequence), decode(expected), name);
                compared += 1;
            }
            clock.await_post_dispatch();
            if failure {
                sql.query_drop("DROP TRIGGER rest_tcp_leave_fault").unwrap();
            }
            same_rows(rows(&mut sql, owner), &step["AfterRows"], name);
            assert_eq!(
                world(store.world_globals().unwrap()),
                world(step["AfterWorld"]["Globals"].clone()),
                "entire after world {name}"
            );
            assert_eq!(documents(&mut sql), step["AfterDocuments"]);
            let before = step["BeforeRows"][0]["StateJson"].as_str().unwrap();
            let after = step["AfterRows"][0]["StateJson"].as_str().unwrap();
            let before: Value = serde_json::from_str(before).unwrap();
            let after: Value = serde_json::from_str(after).unwrap();
            if step["Opcode"] == 9
                && before["gold"].as_i64().unwrap() > after["gold"].as_i64().unwrap()
            {
                paid += 1;
            }
            if step["Opcode"] == 1715
                && before.get("town_rest_seconds").is_some()
                && after.get("town_rest_seconds").is_none()
            {
                zero += 1;
            }
            commands += 1;
        }
        drop(stream);
        game.stop();
    }
    assert_eq!((paid, zero, failed), (1, 1, 1));
    assert_eq!(commands, 46);
    assert!(compared > 900);
    println!(
        "NATIVE_TOWN_REST_HOST_TCP_PASS families=4 commands={commands} frames={compared} c4=real-TCP c9-paid=1 natural-zero=1 failed-C7=1 full-physical-world-docs=source fences=retained selected-rest-admission=enabled"
    );
}
