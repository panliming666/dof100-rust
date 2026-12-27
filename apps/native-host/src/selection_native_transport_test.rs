//! Compiled only into the library unit-test binary. Real local native host
//! transport failure on each original C4 send boundary; no production switch.
use crate::online_delivery::source_transport_fixture as fault_injector;
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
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
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut header = [0u8; 16];
    stream.read_exact(&mut header).unwrap();
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream.read_exact(&mut frame[16..]).unwrap();
    frame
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
fn compare(stream: &mut TcpStream, source: &Value, stage: &str, index: usize) -> usize {
    let frames = source.as_array().unwrap();
    for (n, expected) in frames.iter().enumerate() {
        compare_frame(
            frame(stream),
            &bytes(expected),
            &format!("native C4 fault {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

#[test]
#[ignore = "actual C4 authorized native TCP OS write cuts at seven source boundaries; GitHub Actions only"]
fn actual_csharp_selection_transport_host_tcp() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionTransport"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["TcpCases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        run(case);
    }
}
struct TransportFixtureCleanup {
    sql: Conn,
    done: bool,
}
impl TransportFixtureCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        for statement in [
            "DROP TRIGGER IF EXISTS selection_transport_host_world",
            "DROP TABLE IF EXISTS selection_transport_host_audit",
        ] {
            self.sql.query_drop(statement)?;
        }
        self.done = true;
        Ok(())
    }
}
impl Drop for TransportFixtureCleanup {
    fn drop(&mut self) {
        fault_injector::reset();
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("selection transport fixture cleanup: {error}");
        }
    }
}

fn original_mail_clock(
    operations: &[Value],
    index: usize,
    stage: &str,
    owner: &str,
    id: u16,
) -> u64 {
    let op = &operations[index];
    let now = op["Now"].as_u64().unwrap();
    if !matches!(op["Kind"].as_str(), Some("exchange" | "transport-close"))
        || !bytes(&op["Request"]).starts_with(&[1, 4, 0])
    {
        return now;
    }
    let previous = operations[..index]
        .iter()
        .rev()
        .find(|v| v["Kind"] == "checkpoint")
        .unwrap();
    let next = operations[index + 1..]
        .iter()
        .find(|v| v["Kind"] == "checkpoint")
        .unwrap();
    fn mails(checkpoint: &Value) -> &[Value] {
        checkpoint["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .and_then(|d| d["Payload"]["Mails"].as_array())
            .map_or(&[][..], Vec::as_slice)
    }
    let before = mails(previous);
    let created: Vec<_> = mails(next)
        .iter()
        .filter(|m| {
            m["ToCharId"].as_u64() == Some(u64::from(id))
                && m["ToAccount"].as_str() == Some(owner)
                && m["Sender"] == "赛丽亚"
                && m["Title"] == "满级奖励：最高天装备"
                && !before.iter().any(|old| old["Id"] == m["Id"])
        })
        .collect();
    if created.is_empty() {
        return now;
    }
    assert_eq!(created.len(), 1, "{stage} original highest-level mail");
    let mail = created[0];
    let at = mail["CreatedAt"].as_i64().unwrap();
    let request_seconds = i64::try_from(now / 1000).unwrap();
    // Source C4 has multiple independent saves before mail publication;
    // its actual wall clock may have crossed a second. Replay only the
    // observed external clock, not the document contents or business result.
    assert!((0..=3).contains(&(at - request_seconds)));
    assert_eq!(mail["ExpiresAt"].as_i64().unwrap() - at, 30 * 86400);
    assert_eq!(
        crate::journey::service_day(at).unwrap(),
        crate::journey::service_day(request_seconds).unwrap()
    );
    assert_eq!(at / 3600, request_seconds / 3600);
    let anchored = now.max(u64::try_from(at).unwrap() * 1000);
    assert!(anchored <= next["Now"].as_u64().unwrap());
    anchored
}

fn run(case: &Value) {
    let stage = case["Stage"].as_str().unwrap();
    let id = case["TargetId"].as_u64().unwrap() as u16;
    let (store, mut sql) = database();
    let mut cleanup = TransportFixtureCleanup {
        sql: database().1,
        done: false,
    };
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
    let mut attempted: Option<Vec<u8>> = None;
    let mut observed_error = None;
    let mut published_prefix = 0;
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        clock.now.store(
            original_mail_clock(operations, index, stage, &owner, id),
            Ordering::SeqCst,
        );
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
                compared += compare(&mut stream, &op["Responses"], stage, index);
                connection = Some(stream);
            }
            "send" | "exchange" | "transport-close" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                if op["Kind"] == "transport-close" {
                    assert!(attempted.is_none());
                    assert_eq!(op["EntryQuestSyncPending"], false);
                    assert_eq!(op["TownAvatarRefreshPending"], false);
                    assert_eq!(
                        op["BackpackInitSent"],
                        matches!(stage, "AfterMail" | "Ready")
                    );
                    let expected = bytes(&op["AttemptedFrame"]);
                    let prefix = op["Responses"].as_array().unwrap().len();
                    fault_injector::arm(
                        stream.local_addr().unwrap(),
                        prefix,
                        dof100_wire::MessageKey {
                            class: expected[0],
                            opcode: u16::from_le_bytes(expected[1..3].try_into().unwrap()),
                        },
                        expected[15] == 1,
                    );
                    published_prefix = prefix;
                    attempted = Some(expected);
                }
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], stage, index);
                }
                if op["Kind"] == "transport-close" {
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
                sql.query_drop("CREATE TABLE selection_transport_host_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB").unwrap();
                sql.query_drop(format!("CREATE TRIGGER selection_transport_host_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_transport_host_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}")).unwrap();
            }
            "restart-host" => {
                assert!(connection.is_none());
                auth.stop();
                game.stop();
                let (error, actual) = fault_injector::finish();
                assert!(matches!(
                    error,
                    io::ErrorKind::BrokenPipe
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::ConnectionReset
                ));
                compare_frame(
                    actual,
                    attempted.as_ref().unwrap(),
                    &format!("actual rejected C4 attempted frame {stage}"),
                );
                observed_error = Some(error);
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
                let saves:Vec<(i64,String,String)>=sql.query("SELECT revision,globals_json,role_json FROM selection_transport_host_audit ORDER BY ordinal_value").unwrap();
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
    assert_eq!(checkpoints, 5);
    assert_eq!(restarts, 1);
    assert_eq!(
        closed_faults,
        usize::from(case["FirstClosed"].as_bool().unwrap())
    );
    assert_eq!(exits + closed_faults, 2);
    assert!(connection.is_none() && attempted.is_some() && observed_error.is_some());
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
    game.stop();
    auth.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_SELECTION_TRANSPORT_HOST_CSHARP_PASS stage={stage} prefix={published_prefix} error={observed_error:?} closed={closed_faults} frames={compared} checkpoints={checkpoints} actual-write=true actual-sql=true fresh-host=true"
    );
}

use crate::game::game_career_preview_owner_proof::entry_frame::appearance;
fn compare_frame(mut actual: Vec<u8>, expected: &[u8], label: &str) {
    assert_eq!(&actual[..3], &expected[..3], "frame type {label}");
    let opcode = u16::from_le_bytes(actual[1..3].try_into().unwrap());
    if actual[15] == 1 {
        assert_eq!(
            &actual[7..16],
            &expected[7..16],
            "compressed header {label}"
        );
        let mut a = Vec::new();
        let mut e = Vec::new();
        flate2::read::ZlibDecoder::new(&actual[16..])
            .read_to_end(&mut a)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut e)
            .unwrap();
        assert_eq!(a, e, "complete decompressed body {label}");
        return;
    }
    assert_eq!(actual.len(), expected.len(), "frame length {label}");
    assert_eq!(
        dof100_wire::checksum(&actual[11..]),
        u32::from_le_bytes(actual[7..11].try_into().unwrap()),
        "actual checksum {label}"
    );
    assert_eq!(
        dof100_wire::checksum(&expected[11..]),
        u32::from_le_bytes(expected[7..11].try_into().unwrap()),
        "source checksum {label}"
    );
    if actual[0] == 0 && opcode == 1 {
        let time = |frame: &[u8]| {
            frame[29..34].iter().enumerate().fold(0u64, |n, (i, b)| {
                n | (u64::from((b.rotate_right(2) ^ 0xb5) & 127) << (i * 7))
            })
        };
        assert!(
            time(&actual).abs_diff(time(expected)) <= 3,
            "native clock {label}"
        );
        actual[29..34].copy_from_slice(&expected[29..34]);
    }
    if actual[0] == 0 && matches!(opcode, 2 | 13) && actual.get(16) == Some(&1) {
        appearance::normalize(&mut actual[16..], &expected[16..], opcode == 2);
    }
    if actual[0] == 0 && matches!(opcode, 1755 | 66) {
        let offsets = if opcode == 1755 {
            assert_eq!(actual[16], expected[16]);
            assert_eq!(actual.len(), 17 + usize::from(actual[16]) * 9);
            (0..usize::from(actual[16]))
                .map(|i| 18 + i * 9)
                .collect::<Vec<_>>()
        } else {
            assert_eq!(actual.len(), 27);
            assert_eq!(&actual[16..19], &expected[16..19]);
            vec![19]
        };
        for at in offsets {
            let a = u64::from_le_bytes(actual[at..at + 8].try_into().unwrap());
            let e = u64::from_le_bytes(expected[at..at + 8].try_into().unwrap());
            if e == u64::from(u32::MAX) {
                assert_eq!(a, e, "solo sentinel {label}");
            } else {
                assert!(a.abs_diff(e) <= 3, "contract TTL {label}");
            }
            actual[at..at + 8].copy_from_slice(&expected[at..at + 8]);
        }
    }
    let checksum = dof100_wire::checksum(&actual[11..]);
    actual[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(actual, expected, "all frame bytes {label}");
}
fn database() -> (NativeMysqlStore, Conn) {
    let name = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_rest_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("selection service schema {error}"),
    };
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&name))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    (store, sql)
}
fn seed(sql: &mut Conn, case: &Value) -> (NativeAccountSnapshot, Vec<CharacterRecord>) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let accounts: Vec<AccountRecord> = serde_json::from_value(case["AllAccounts"].clone()).unwrap();
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let all: Vec<CharacterRecord> = serde_json::from_value(case["AllCharacters"].clone()).unwrap();
    for (ordinal, row) in all.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    let snapshot = NativeAccountSnapshot {
        revision: case["InputRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
        globals: case["InputGlobals"].clone(),
    };
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    for doc in case["DocumentsBefore"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Payload"].to_string()}).unwrap();
    }
    (snapshot, all)
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "role values {label}"
    );
    let mut metadata = expected.clone();
    metadata.state_json = actual.state_json.clone();
    assert_eq!(actual, &metadata, "complete role metadata {label}");
}

struct ShopFixtureCleanup {
    sql: Conn,
    done: bool,
}
impl ShopFixtureCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        for statement in [
            "DROP TRIGGER IF EXISTS shop_close_world",
            "DROP TABLE IF EXISTS shop_close_audit",
        ] {
            self.sql.query_drop(statement)?;
        }
        self.done = true;
        Ok(())
    }
}
impl Drop for ShopFixtureCleanup {
    fn drop(&mut self) {
        fault_injector::reset();
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("shop close fixture cleanup: {error}");
        }
    }
}

#[test]
#[ignore = "original C63 positive wallet, actual non-Town/owner/length/ready and socket write faults; Actions only"]
fn actual_csharp_shop_close_native_tcp() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionTransport"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["ShopCloseCases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        run_shop_close(case);
    }
}
fn run_shop_close(case: &Value) {
    let stage = case["Stage"].as_str().unwrap();
    let normal = stage == "ShopCloseNormal";
    let id = case["TargetId"].as_u64().unwrap() as u16;
    let (store, mut sql) = database();
    let mut cleanup = ShopFixtureCleanup {
        sql: database().1,
        done: false,
    };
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
    let mut suspended: Option<TcpStream> = None;
    let mut owner_swaps = 0;
    let mut compared = 0usize;
    let mut selections = 0;
    let mut exits = 0;
    let mut checkpoints = 0;
    let mut restarts = 0;
    let mut closed_faults = 0;
    let mut attempted: Option<Vec<u8>> = None;
    let mut observed_error = None;
    let mut published_prefix = 0;
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        clock.now.store(
            original_mail_clock(operations, index, stage, &owner, id),
            Ordering::SeqCst,
        );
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
                compared += compare(&mut stream, &op["Responses"], stage, index);
                connection = Some(stream);
            }
            "send" | "exchange" | "transport-close" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                if op["Kind"] == "transport-close" {
                    assert!(attempted.is_none());
                    assert_eq!(op["EntryQuestSyncPending"], stage == "Wallet");
                    let expected = bytes(&op["AttemptedFrame"]);
                    let prefix = op["Responses"].as_array().unwrap().len();
                    fault_injector::arm(
                        stream.local_addr().unwrap(),
                        prefix,
                        dof100_wire::MessageKey {
                            class: expected[0],
                            opcode: u16::from_le_bytes(expected[1..3].try_into().unwrap()),
                        },
                        expected[15] == 1,
                    );
                    published_prefix = prefix;
                    attempted = Some(expected);
                }
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], stage, index);
                }
                if op["Kind"] == "transport-close" {
                    closed(stream, stage);
                    connection = None;
                    closed_faults += 1;
                } else if request[..3] == [1, 3, 0] {
                    closed(stream, stage);
                    connection = None;
                    exits += 1;
                }
            }
            "suspend-connection" => {
                assert!(connection.is_some() && suspended.is_none());
                suspended = connection.take();
            }
            "owner-swap" => {
                assert!(connection.is_some() && suspended.is_some());
                std::mem::swap(&mut connection, &mut suspended);
                owner_swaps += 1;
            }
            "resume-connection" => {
                assert!(connection.is_none() && suspended.is_some());
                connection = suspended.take();
            }
            "audit-on" => {
                sql.query_drop("CREATE TABLE shop_close_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB").unwrap();
                sql.query_drop(format!("CREATE TRIGGER shop_close_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO shop_close_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}")).unwrap();
            }
            "restart-host" => {
                assert!(connection.is_none());
                auth.stop();
                game.stop();
                if let Some(expected) = attempted.as_ref() {
                    let (error, actual) = fault_injector::finish();
                    assert!(matches!(
                        error,
                        io::ErrorKind::BrokenPipe
                            | io::ErrorKind::ConnectionAborted
                            | io::ErrorKind::ConnectionReset
                    ));
                    compare_frame(
                        actual,
                        expected,
                        &format!("actual rejected C63 attempted frame {stage}"),
                    );
                    observed_error = Some(error);
                } else {
                    assert!(normal);
                }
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
                let saves:Vec<(i64,String,String)>=sql.query("SELECT revision,globals_json,role_json FROM shop_close_audit ORDER BY ordinal_value").unwrap();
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
    assert_eq!(selections, if normal { 3 } else { 2 });
    assert_eq!(checkpoints, if normal { 23 } else { 12 });
    assert_eq!(restarts, 1);
    assert_eq!(owner_swaps, if normal { 2 } else { 0 });
    assert_eq!(closed_faults, usize::from(!normal));
    assert_eq!(exits, if normal { 3 } else { 1 });
    assert!(connection.is_none() && suspended.is_none());
    assert_eq!(attempted.is_some(), !normal);
    assert_eq!(observed_error.is_some(), !normal);
    assert_eq!(
        published_prefix,
        if normal {
            0
        } else if stage == "Wallet" {
            1
        } else {
            6
        }
    );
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
    game.stop();
    auth.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_SHOP_CLOSE_CSHARP_PASS mode={} frames={compared} checkpoints={checkpoints} prefix={published_prefix} actual-write-error={observed_error:?} positive-wallet=true actual-sql=true fresh-host=true",
        if normal { "normal" } else { stage }
    );
}
