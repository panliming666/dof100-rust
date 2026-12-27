use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::prelude::Queryable;
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};

struct Clock {
    now: AtomicU64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    stream
}
fn http(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = connect(address);
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 16];
    stream.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream.read_exact(&mut frame[16..])?;
    Ok(frame)
}
fn closed(stream: &mut TcpStream, stage: &str) {
    let mut byte = [0];
    match stream.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("original C4 close boundary {stage}: {other:?}"),
    }
}
fn compare(
    stream: &mut TcpStream,
    source: &Value,
    stage: &str,
    index: usize,
    store: &NativeMysqlStore,
    owner: &str,
) -> usize {
    let frames = source.as_array().unwrap();
    for (n, expected) in frames.iter().enumerate() {
        let expected = bytes(expected);
        let actual=frame(stream).unwrap_or_else(|error| {
            let snapshot=store.account_snapshot(owner).unwrap();
            let rows=snapshot.characters.iter().map(|row| {
                let state=row.state().unwrap();
                let guard=dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(row);
                serde_json::json!({"id":row.id,"fatigue":state["fatigue"],"limit":state["fatigue_limit"],
                    "gm_room_fatigue":state["gm_room_fatigue"],"solo_black_diamond":state["solo_black_diamond"],
                    "ordinary_entry_guard":format!("{guard:?}")})
            }).collect::<Vec<_>>();
            panic!("native C4 fault {stage} step{index} frame{n} expected=({},{}) read={error:?} revision={} actual_rows={rows:?}",expected[0],u16::from_le_bytes(expected[1..3].try_into().unwrap()),snapshot.revision)
        });
        packet_support::compare(
            actual,
            &expected,
            &format!("native C4 fault {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

#[test]
#[ignore = "eleven actual original C4 independent SQL fault stages and fresh physical re-login; GitHub Actions only"]
fn actual_csharp_selection_independent_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["TcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 11);
    for case in cases {
        run(case);
    }
}
#[test]
#[ignore = "additional native C4 migration, shared quest and account/guild world failures; GitHub Actions only"]
fn actual_csharp_selection_additional_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["ExtraTcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        run(case);
    }
}
#[test]
#[ignore = "remaining actual C4 perk, fragment and grave document independent failures; GitHub Actions only"]
fn actual_csharp_selection_remaining_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["RemainingTcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        if case["Stage"] == "Perks" {
            let row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
            assert_eq!(
                row.state().unwrap()["gm_room_fatigue"],
                serde_json::json!({"extra":32,"baseLeft":156})
            );
            let guard =
                dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch;
            assert!(
                guard(&row).is_ok(),
                "original successful native Perks ledger admitted"
            );
            for invalid in [
                serde_json::json!("bad"),
                serde_json::json!({"extra":"32","baseLeft":156}),
                serde_json::json!({"extra":157,"baseLeft":156}),
                serde_json::json!({"extra":32,"baseLeft":-1}),
                serde_json::json!({"extra":32,"baseLeft":156,"spentAboveLimit":-1}),
                serde_json::json!({"extra":32,"baseLeft":156,"unimplemented":true}),
            ] {
                let mut malformed = row.clone();
                let mut state = malformed.state().unwrap();
                state["gm_room_fatigue"] = invalid;
                malformed.state_json = state.to_string();
                assert!(
                    guard(&malformed).is_err(),
                    "unsupported fatigue ledger remains refused"
                );
            }
        }
        run(case);
    }
}
fn run(case: &Value) {
    let stage = case["Stage"].as_str().unwrap();
    let id = case["TargetId"].as_u64().unwrap() as u16;
    let (store, mut sql) = database();
    let (initial, initial_rows) = seed(&mut sql, case);
    let owner = initial.account.id;
    let mut store = Arc::new(store);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let start = |store: Arc<NativeMysqlStore>| {
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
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
        (auth, auth_address, game, address)
    };
    let (mut auth, mut auth_address, mut game, mut address) = start(Arc::clone(&store));
    let mut connection: Option<TcpStream> = None;
    let mut compared = 0usize;
    let mut selections = 0;
    let mut exits = 0;
    let mut checkpoints = 0;
    let mut restarts = 0;
    let mut closed_faults = 0;
    let mut actual_attempts = 0;
    for (index, op) in case["Operations"].as_array().unwrap().iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        match op["Kind"].as_str().unwrap() {
            "http" => assert_eq!(
                http(auth_address, &bytes(&op["Body"])),
                bytes(&op["Response"])
            ),
            "connect" => {
                let mut stream = connect(address);
                compared += compare(&mut stream, &op["Responses"], stage, index, &store, &owner);
                connection = Some(stream);
            }
            "send" | "exchange" | "close-exchange" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], stage, index, &store, &owner);
                }
                if op["Kind"] == "close-exchange" {
                    closed(stream, stage);
                    connection = None;
                    closed_faults += 1;
                } else if request[..3] == [1, 3, 0] {
                    closed(stream, stage);
                    connection = None;
                    exits += 1;
                }
            }
            "audit-on" => {
                sql.query_drop("CREATE TABLE selection_native_fault_attempts (field VARCHAR(32)) ENGINE=MyISAM").unwrap();
                sql.query_drop("CREATE TABLE selection_native_fault_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB").unwrap();
                sql.query_drop(format!("CREATE TRIGGER selection_native_fault_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_native_fault_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}")).unwrap();
            }
            "fault-on" => {
                let (table, condition) = if case["RejectDocument"] == true {
                    (
                        "cn100_documents",
                        if stage == "GraveDocument" {
                            format!(
                                "OLD.document_key='auction-mailbox' AND JSON_EXTRACT(OLD.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NOT NULL AND JSON_EXTRACT(NEW.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NULL"
                            )
                        } else {
                            "OLD.document_key='auction-mailbox'".to_owned()
                        },
                    )
                } else if case["WorldFault"] == true {
                    (
                        "cn100_world",
                        case["Predicate"].as_str().unwrap().to_owned(),
                    )
                } else {
                    (
                        "cn100_characters",
                        format!(
                            "OLD.character_id={id} AND ({})",
                            case["Predicate"].as_str().unwrap()
                        ),
                    )
                };
                sql.query_drop(format!("CREATE TRIGGER selection_native_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO selection_native_fault_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C4 independent save rejected'; END IF; END")).unwrap();
            }
            "fault-off" => {
                sql.query_drop("DROP TRIGGER IF EXISTS selection_native_fault")
                    .unwrap();
            }
            "restart-host" => {
                assert!(connection.is_none());
                auth.stop();
                game.stop();
                store = Arc::new(database().0);
                (auth, auth_address, game, address) = start(Arc::clone(&store));
                restarts += 1;
            }
            "checkpoint" => {
                let snapshot = store.account_snapshot(&owner).unwrap();
                let label = op["Label"].as_str().unwrap();
                assert_eq!(
                    snapshot.revision,
                    op["Revision"].as_i64().unwrap(),
                    "{stage} {label} actual revision"
                );
                assert_eq!(
                    snapshot.globals, op["Globals"],
                    "{stage} {label} actual globals"
                );
                let raw: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
                    .unwrap();
                let rows: Vec<CharacterRecord> = raw
                    .iter()
                    .map(|r| serde_json::from_str(r).unwrap())
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(op["Rows"].clone()).unwrap();
                assert_eq!(rows.len(), expected.len());
                for (row, expected) in rows.iter().zip(&expected) {
                    equal(row, expected, &format!("{stage} {label} physical row"));
                }
                if snapshot.revision == initial.revision {
                    assert_eq!(
                        rows, initial_rows,
                        "{stage} zero-write raw physical source state"
                    );
                }
                let docs:Vec<(String,i64,String)>=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs:Vec<Value>=docs.into_iter().map(|(key, revision, raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(
                    Value::Array(docs),
                    op["Documents"],
                    "{stage} {label} actual document boundary"
                );
                let attempts: u64 = sql
                    .query_first("SELECT COUNT(*) FROM selection_native_fault_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    attempts,
                    op["Attempts"].as_u64().unwrap(),
                    "{stage} actual rejected storage attempts"
                );
                if label == "fault-result" {
                    assert!(
                        attempts > 0,
                        "{stage} cannot treat early unsupported admission as source fault"
                    );
                    actual_attempts = attempts;
                }
                let saves:Vec<(i64,String,String)>=sql.query("SELECT revision,globals_json,role_json FROM selection_native_fault_audit ORDER BY ordinal_value").unwrap();
                let source_saves = op["WorldSaves"].as_array().unwrap();
                assert_eq!(
                    saves.len(),
                    source_saves.len(),
                    "{stage} {label} actual independent committed stages"
                );
                for ((revision, globals, row), source) in saves.into_iter().zip(source_saves) {
                    assert_eq!(revision, source["Revision"].as_i64().unwrap());
                    assert_eq!(
                        serde_json::from_str::<Value>(&globals).unwrap(),
                        source["Globals"]
                    );
                    equal(
                        &serde_json::from_str::<CharacterRecord>(&row).unwrap(),
                        &serde_json::from_value::<CharacterRecord>(source["Row"].clone()).unwrap(),
                        &format!("{stage} {label} source independent save"),
                    );
                }
                checkpoints += 1;
            }
            kind => panic!("unexpected actual native C4 fault stage operation {kind}"),
        }
    }
    assert_eq!(selections, 2);
    assert_eq!(checkpoints, 4);
    assert_eq!(restarts, 1);
    assert_eq!(
        closed_faults,
        usize::from(case["FirstClosed"].as_bool().unwrap())
    );
    assert_eq!(exits + closed_faults, 2);
    assert!(connection.is_none() && actual_attempts > 0);
    let snapshot = store.account_snapshot(&owner).unwrap();
    assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
    assert_eq!(snapshot.globals, case["AfterGlobals"]);
    let raw: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let rows: Vec<CharacterRecord> = raw
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let expected: Vec<CharacterRecord> = serde_json::from_value(case["AfterRows"].clone()).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, expected) in rows.iter().zip(&expected) {
        equal(
            row,
            expected,
            "actual native C4 final recovered physical row",
        );
    }
    sql.query_drop("DROP TRIGGER IF EXISTS selection_native_fault_world")
        .unwrap();
    sql.query_drop("DROP TABLE IF EXISTS selection_native_fault_audit")
        .unwrap();
    sql.query_drop("DROP TABLE IF EXISTS selection_native_fault_attempts")
        .unwrap();
    game.stop();
    auth.stop();
    println!(
        "NATIVE_SELECTION_NATIVE_FAULT_TCP_CSHARP_PASS stage={stage} attempts={actual_attempts} closed={closed_faults} frames={compared} checkpoints={checkpoints} actual-sql=true fresh-host=true"
    );
}
