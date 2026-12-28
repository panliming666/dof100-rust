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

const ROSTER_STATUS_TRANSPORT_TRIGGERS: [&str; 4] = [
    "roster_status_transport_world",
    "roster_status_transport_role",
    "roster_status_transport_doc_update",
    "roster_status_transport_doc_insert",
];

struct RosterStatusTransportCleanup {
    sql: Conn,
    done: bool,
}
impl RosterStatusTransportCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        for name in ROSTER_STATUS_TRANSPORT_TRIGGERS {
            self.sql
                .query_drop(format!("DROP TRIGGER IF EXISTS {name}"))?;
        }
        self.sql
            .query_drop("DROP TABLE IF EXISTS roster_status_transport_attempts")?;
        self.done = true;
        Ok(())
    }
}
impl Drop for RosterStatusTransportCleanup {
    fn drop(&mut self) {
        fault_injector::reset();
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("C637 transport fixture cleanup: {error}");
        }
    }
}

#[derive(Debug, PartialEq)]
struct RosterStatusTransportRaw {
    world: (i64, String),
    accounts: Vec<(String, i64, String)>,
    rows: Vec<(u16, String, u16, String, i64, String)>,
    documents: Vec<(String, i64, String)>,
}
fn roster_status_transport_raw(sql: &mut Conn) -> RosterStatusTransportRaw {
    RosterStatusTransportRaw {
        world: sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap(),
        accounts: sql
            .query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
            .unwrap(),
        rows: sql
            .query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value")
            .unwrap(),
        documents: sql
            .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
            .unwrap(),
    }
}

#[test]
#[ignore = "original own-roster C637 normal/wrong-length actual socket write failure; Actions only"]
fn actual_csharp_roster_status_transport_native_tcp() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionTransport"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["RosterStatusCases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        run_roster_status_transport(case);
    }
}

fn run_roster_status_transport(case: &Value) {
    let mode = case["Mode"].as_str().unwrap();
    let expected: &[u8] = match mode {
        "normal" => &[1, 0],
        "wrong-length" => &[0, 1, 0],
        _ => panic!("unknown original C637 mode {mode}"),
    };
    let (store, mut sql) = database();
    let mut cleanup = RosterStatusTransportCleanup {
        sql: database().1,
        done: false,
    };
    let (initial, _) = seed(&mut sql, case);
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
    let mut baseline = None;
    let mut attempted = None;
    let mut observed_error = None;
    let mut compared = 0;
    let mut checkpoints = 0;
    let mut https = 0;
    let mut probes = 0;
    let mut failures = 0;
    let mut restarts = 0;
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        match op["Kind"].as_str().unwrap() {
            "http" => {
                assert_eq!(
                    http(auth_address, &bytes(&op["Body"])),
                    bytes(&op["Response"])
                );
                https += 1;
            }
            "connect" => {
                let mut stream = connect(address);
                compared += compare(&mut stream, &op["Responses"], mode, index);
                connection = Some(stream);
            }
            "exchange" | "transport-close" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                if request[..3] == [1, 125, 2] {
                    assert_eq!(
                        &request[13..],
                        if mode == "normal" { &[][..] } else { &[0][..] }
                    );
                    if op["Kind"] == "transport-close" {
                        assert!(attempted.is_none());
                        assert_eq!(op["ActualSourceWriteError"], true);
                        assert_eq!(op["SourceNativeLog"], true);
                        let frame = bytes(&op["AttemptedFrame"]);
                        assert_eq!(&frame[..3], &[1, 125, 2]);
                        assert_eq!(&frame[16..], expected);
                        assert_eq!(
                            u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                            op["SourceAttemptedSequence"].as_u64().unwrap() as u16
                        );
                        assert_eq!(
                            frame[16..].len(),
                            op["SourceAttemptedBodyLength"].as_u64().unwrap() as usize
                        );
                        assert_eq!(
                            op["SourceAttemptTag"],
                            if mode == "normal" {
                                "transfer-roster-empty637"
                            } else {
                                "transfer-roster-rejected637"
                            }
                        );
                        assert!(op["Responses"].as_array().unwrap().is_empty());
                        fault_injector::arm(
                            stream.local_addr().unwrap(),
                            0,
                            dof100_wire::MessageKey {
                                class: 1,
                                opcode: 637,
                            },
                            false,
                        );
                        attempted = Some(frame);
                    } else {
                        let replies = op["Responses"].as_array().unwrap();
                        assert_eq!(replies.len(), 1);
                        let frame = bytes(&replies[0]);
                        assert_eq!(&frame[..3], &[1, 125, 2]);
                        assert_eq!(&frame[16..], expected);
                        probes += 1;
                    }
                }
                stream.write_all(&request).unwrap();
                compared += compare(stream, &op["Responses"], mode, index);
                if op["Kind"] == "transport-close" || request[..3] == [1, 3, 0] {
                    closed(stream, mode);
                    connection = None;
                    failures += usize::from(op["Kind"] == "transport-close");
                }
            }
            "audit-on" => {
                baseline = Some(roster_status_transport_raw(&mut sql));
                sql.query_drop(
                    "CREATE TABLE roster_status_transport_attempts (field VARCHAR(32)) ENGINE=MyISAM",
                )
                .unwrap();
                for (name, action, table) in [
                    (ROSTER_STATUS_TRANSPORT_TRIGGERS[0], "UPDATE", "cn100_world"),
                    (
                        ROSTER_STATUS_TRANSPORT_TRIGGERS[1],
                        "UPDATE",
                        "cn100_characters",
                    ),
                    (
                        ROSTER_STATUS_TRANSPORT_TRIGGERS[2],
                        "UPDATE",
                        "cn100_documents",
                    ),
                    (
                        ROSTER_STATUS_TRANSPORT_TRIGGERS[3],
                        "INSERT",
                        "cn100_documents",
                    ),
                ] {
                    sql.query_drop(format!("CREATE TRIGGER {name} BEFORE {action} ON {table} FOR EACH ROW BEGIN INSERT INTO roster_status_transport_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only native C637 socket proof'; END")).unwrap();
                }
            }
            "restart-host" => {
                assert!(connection.is_none());
                auth.stop();
                game.stop();
                let (error, frame) = fault_injector::finish();
                assert!(matches!(
                    error,
                    io::ErrorKind::BrokenPipe
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::ConnectionReset
                ));
                compare_frame(frame, attempted.as_ref().unwrap(), mode);
                observed_error = Some(error);
                store = Arc::new(database().0);
                (auth, auth_address, game, address) = start(Arc::clone(&store));
                restarts += 1;
            }
            "checkpoint" => {
                let raw = roster_status_transport_raw(&mut sql);
                assert_eq!(&raw, baseline.as_ref().unwrap());
                let snapshot = store.account_snapshot(&owner).unwrap();
                assert_eq!(snapshot.revision, op["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, op["Globals"]);
                let expected_rows: Vec<CharacterRecord> =
                    serde_json::from_value(op["Rows"].clone()).unwrap();
                assert_eq!(raw.rows.len(), expected_rows.len());
                for (i, ((id, owner, slot, name, ordinal, json), expected)) in
                    raw.rows.iter().zip(&expected_rows).enumerate()
                {
                    let actual: CharacterRecord = serde_json::from_str(json).unwrap();
                    assert_eq!(
                        (*id, owner, *slot, name, *ordinal),
                        (
                            actual.id,
                            &actual.account_id,
                            actual.slot,
                            &actual.name,
                            i as i64
                        )
                    );
                    equal(&actual, expected, mode);
                }
                let docs = Value::Array(
                    raw.documents
                        .iter()
                        .map(|(key, revision, raw)| {
                            serde_json::json!({
                                "Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(raw).unwrap()
                            })
                        })
                        .collect(),
                );
                assert_eq!(docs, op["Documents"]);
                assert_eq!(op["Attempts"], 0);
                let count: u64 = sql
                    .query_first("SELECT COUNT(*) FROM roster_status_transport_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(count, 0);
                checkpoints += 1;
            }
            kind => panic!("unexpected source C637 socket proof operation {kind}"),
        }
    }
    assert_eq!(
        (https, probes, failures, restarts, checkpoints),
        (2, 2, 1, 1, 6)
    );
    assert!(connection.is_none() && attempted.is_some() && observed_error.is_some());
    game.stop();
    auth.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_ROSTER_STATUS_TRANSPORT_CSHARP_PASS mode={mode} frames={compared} checkpoints={checkpoints} received-prefix=0 actual-write-error={observed_error:?} actual-sql-attempts=0 fresh-host=true"
    );
}

const WARM_OVERVIEW_TRIGGERS: [(&str, &str); 5] = [
    ("overview_world", "UPDATE ON cn100_world"),
    ("overview_role", "UPDATE ON cn100_characters"),
    ("overview_account", "UPDATE ON cn100_accounts"),
    ("overview_doc_update", "UPDATE ON cn100_documents"),
    ("overview_doc_insert", "INSERT ON cn100_documents"),
];

struct WarmOverviewCleanup(Conn);
impl WarmOverviewCleanup {
    fn clear(&mut self) {
        for (name, _) in WARM_OVERVIEW_TRIGGERS {
            self.0
                .query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
                .unwrap();
        }
        self.0
            .query_drop("DROP TABLE IF EXISTS overview_attempts")
            .unwrap();
    }
}
impl Drop for WarmOverviewCleanup {
    fn drop(&mut self) {
        for (name, _) in WARM_OVERVIEW_TRIGGERS {
            let _ = self.0.query_drop(format!("DROP TRIGGER IF EXISTS {name}"));
        }
        let _ = self.0.query_drop("DROP TABLE IF EXISTS overview_attempts");
    }
}
fn overview_request(stream: &mut TcpStream, seq: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet[11..13].copy_from_slice(&seq.to_le_bytes());
    *seq = seq.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn overview_barrier(
    stream: &mut TcpStream,
    seq: &mut u16,
    opcode: u16,
    body: &[u8],
    notices: usize,
) -> Vec<Vec<u8>> {
    overview_request(stream, seq, opcode, body);
    overview_request(stream, seq, 469, &[]);
    let mut seen = 0;
    let mut frames = Vec::new();
    for _ in 0..500 {
        let packet = frame(stream);
        let hit = packet[..3] == [0, 146, 1];
        frames.push(packet);
        if hit {
            seen += 1;
            if seen == notices {
                return frames;
            }
        }
    }
    panic!("actual C469 warm overview barrier missing");
}
fn overview_compare(actual: &[u8], expected: &[u8], label: &str) {
    assert_eq!(&actual[..7], &expected[..7], "exact frame header {label}");
    assert_eq!(actual[15], 0, "warm UI source/native is uncompressed");
    for packet in [actual, expected] {
        assert_eq!(
            dof100_wire::checksum(&packet[11..]).to_le_bytes(),
            packet[7..11],
            "actual checksum {label}"
        );
    }
    // The C4 initial frame counts are covered by their own gate. Relative
    // sequence within this separately delimited real UI transaction is checked
    // independently below; the command body and every other header byte is exact.
    assert_eq!(&actual[13..], &expected[13..], "exact frame body {label}");
}

#[test]
#[ignore = "actual own-account ordinary C4 initialized C1395 overview; Actions only"]
fn actual_csharp_warm_adventure_overview_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("WARM_ADVENTURE_OVERVIEW_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let id = source["TargetId"].as_u64().unwrap() as u16;
    let hero = source["HeroId"].as_u64().unwrap() as u16;
    assert_ne!(id, hero);
    assert_eq!(
        source["QueueKeys"],
        serde_json::json!([
            "pending_arad_conquest_mail",
            "pending_adventure_weekly_mail",
            "pending_title_section_mail"
        ])
    );
    let (store, mut sql) = database();
    let mut cleanup = WarmOverviewCleanup(database().1);
    let (initial, all) = seed(&mut sql, &source);
    assert_eq!(all.len(), 2);
    let owner = initial.account.id;
    assert_eq!(owner, source["Owner"].as_str().unwrap());
    assert!(all.iter().all(|r| r.account_id == owner));
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let entries = source["Entries"].as_array().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for (case, (label, target)) in cases.iter().zip([
        ("self", id),
        ("zero", 0),
        ("all-ones", u16::MAX),
        ("repeat", id),
        ("fresh-host", 0),
    ]) {
        assert_eq!(case["Label"], label);
        assert_eq!(case["Target"], target);
        assert_eq!(case["Attempts"], 0);
        assert_eq!(case["RawBefore"], case["RawAfter"]);
    }
    let mut all_frames = 0;
    let mut compared = 0;
    let mut current_store = Arc::new(store);
    for (entry, start, end) in [("first", 0, 4), ("fresh", 4, 5)] {
        let login = entries.iter().find(|e| e["Label"] == entry).unwrap();
        let entered = entries
            .iter()
            .find(|e| e["Label"] == format!("{entry}-entry"))
            .unwrap();
        assert_eq!(entered["SourceWarm"], true);
        clock
            .now
            .store(login["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(current_store.clone(), pending.clone())),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            current_store.clone(),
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
            http(auth_address, &bytes(&login["Body"])),
            bytes(&login["Response"])
        );
        let mut stream = connect(address);
        assert_eq!(frame(&mut stream)[..3], [1, 1, 0]);
        let mut seq = 0;
        let login_body: Value = serde_json::from_slice(&bytes(&login["Body"])).unwrap();
        let mac = login_body["mac"].as_str().unwrap();
        overview_request(
            &mut stream,
            &mut seq,
            585,
            &[&[0u8; 8][..], mac.as_bytes()].concat(),
        );
        overview_request(&mut stream, &mut seq, 8, &[]);
        let mut roster_seen = false;
        for _ in 0..30 {
            let f = frame(&mut stream);
            if f[..3] == [0, 2, 0] {
                roster_seen = true;
            }
            if f[..3] == [0, 231, 6] {
                break;
            }
        }
        assert!(roster_seen, "native original own C8");
        let mut mid = Vec::new();
        mid.extend((owner.len() as u32).to_le_bytes());
        mid.extend(owner.as_bytes());
        mid.extend([0]);
        mid.extend(0u32.to_le_bytes());
        mid.extend([0]);
        mid.extend(0u32.to_le_bytes());
        mid.extend(512u32.to_le_bytes());
        mid.extend([0; 526]);
        overview_request(&mut stream, &mut seq, 1, &mid);
        let f = frame(&mut stream);
        assert_eq!(&f[..3], &[1, 1, 0]);
        assert_eq!(f[16], 1);
        clock
            .now
            .store(entered["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let selection = overview_barrier(&mut stream, &mut seq, 4, &[0, 0], 2);
        assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        assert!(selection.iter().any(|f| f[..3] == [0, 195, 2]));
        assert!(selection.iter().any(|f| f[..3] == [0, 227, 6]));
        overview_barrier(&mut stream, &mut seq, 1715, &[0; 16], 1);
        sql.query_drop("CREATE TABLE overview_attempts (marker VARCHAR(32)) ENGINE=MyISAM")
            .unwrap();
        for (name, clause) in WARM_OVERVIEW_TRIGGERS {
            sql.query_drop(format!("CREATE TRIGGER {name} BEFORE {clause} FOR EACH ROW BEGIN INSERT INTO overview_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='own warm overview must not save'; END")).unwrap();
        }
        for case in &cases[start..end] {
            let label = case["Label"].as_str().unwrap();
            let target = case["Target"].as_u64().unwrap() as u16;
            clock
                .now
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let before = roster_status_transport_raw(&mut sql);
            let warm = current_store.account_snapshot(&owner).unwrap();
            assert_eq!(
                warm.globals, case["Globals"],
                "source/native warm world {label}"
            );
            let expected_rows: Vec<CharacterRecord> =
                serde_json::from_value(case["Rows"].clone()).unwrap();
            assert_eq!(warm.characters.len(), expected_rows.len());
            for expected in &expected_rows {
                let actual = warm
                    .characters
                    .iter()
                    .find(|r| r.id == expected.id)
                    .unwrap();
                equal(actual, expected, label);
            }
            let actual = overview_barrier(&mut stream, &mut seq, 1395, &target.to_le_bytes(), 1);
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(
                actual.len(),
                expected.len() + 1,
                "warm overview frames {label}"
            );
            assert_eq!(expected.len(), 14);
            let first_actual = u16::from_le_bytes(actual[0][11..13].try_into().unwrap());
            let first_source = u16::from_le_bytes(bytes(&expected[0])[11..13].try_into().unwrap());
            for (index, exp) in expected.iter().enumerate() {
                let exp = bytes(exp);
                overview_compare(&actual[index], &exp, label);
                assert_eq!(
                    u16::from_le_bytes(actual[index][11..13].try_into().unwrap())
                        .wrapping_sub(first_actual),
                    u16::from_le_bytes(exp[11..13].try_into().unwrap()).wrapping_sub(first_source),
                    "relative sequence {label}"
                );
            }
            assert_eq!(&actual[13][..3], &[1, 115, 5]);
            assert_eq!(actual[13][16], 1);
            overview_compare(actual.last().unwrap(), &bytes(&case["Barrier"]), label);
            assert_eq!(
                roster_status_transport_raw(&mut sql),
                before,
                "zero physical write {label}"
            );
            let attempts: u64 = sql
                .query_first("SELECT COUNT(*) FROM overview_attempts")
                .unwrap()
                .unwrap();
            assert_eq!(attempts, 0);
            all_frames += expected.len();
            compared += 1;
        }
        cleanup.clear();
        overview_request(&mut stream, &mut seq, 3, &[0]);
        assert_eq!(&frame(&mut stream)[..3], &[1, 3, 0]);
        closed(&mut stream, entry);
        game.stop();
        auth.stop();
        current_store = Arc::new(database().0);
    }
    assert_eq!((compared, all_frames), (5, 70));
    println!(
        "NATIVE_WARM_ADVENTURE_OVERVIEW_PASS cases=5 frames=70 actual-own-http-c4=true zero-sql-attempts=true fresh-host=true"
    );
}

const OWN_DISPLAY_TRIGGERS: [(&str, &str); 4] = [
    ("display_role", "UPDATE ON cn100_characters"),
    ("display_account", "UPDATE ON cn100_accounts"),
    ("display_doc_update", "UPDATE ON cn100_documents"),
    ("display_doc_insert", "INSERT ON cn100_documents"),
];
struct OwnDisplayCleanup(Conn);
impl OwnDisplayCleanup {
    fn clear(&mut self) {
        self.0
            .query_drop("DROP TRIGGER IF EXISTS display_world")
            .unwrap();
        for (name, _) in OWN_DISPLAY_TRIGGERS {
            self.0
                .query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
                .unwrap();
        }
        self.0
            .query_drop("DROP TABLE IF EXISTS display_attempts")
            .unwrap();
    }
}
impl Drop for OwnDisplayCleanup {
    fn drop(&mut self) {
        let _ = self.0.query_drop("DROP TRIGGER IF EXISTS display_world");
        for (name, _) in OWN_DISPLAY_TRIGGERS {
            let _ = self.0.query_drop(format!("DROP TRIGGER IF EXISTS {name}"));
        }
        let _ = self.0.query_drop("DROP TABLE IF EXISTS display_attempts");
    }
}
fn display_world_guard(sql: &mut Conn, fail: bool) {
    sql.query_drop("DROP TRIGGER IF EXISTS display_world")
        .unwrap();
    let denial = if fail {
        " SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual own display world failure';"
    } else {
        ""
    };
    sql.query_drop(format!("CREATE TRIGGER display_world BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO display_attempts VALUES('world');{denial} END")).unwrap();
}
fn display_attempts(sql: &mut Conn, marker: &str) -> u64 {
    sql.exec_first(
        "SELECT COUNT(*) FROM display_attempts WHERE marker=:marker",
        params! {"marker"=>marker},
    )
    .unwrap()
    .unwrap()
}
fn display_other_equal(before: &RosterStatusTransportRaw, after: &RosterStatusTransportRaw) {
    assert_eq!(before.accounts, after.accounts, "no account row write");
    assert_eq!(before.rows, after.rows, "no character row write");
    assert_eq!(before.documents, after.documents, "no document write");
}
fn without_display(mut value: Value, owner: &str) -> Value {
    value["AdventureAccounts"][owner]
        .as_object_mut()
        .unwrap()
        .shift_remove("Display");
    value
}
fn display_profile_member(frame: &[u8], reply: bool) -> i32 {
    let at = 16 + usize::from(reply) + 18 + 0x48 + 8;
    i32::from_le_bytes(frame[at..at + 4].try_into().unwrap())
}
fn display_compare(actual: &[Vec<u8>], witnessed: &Value, label: &str) {
    let expected = witnessed["Frames"].as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len() + 1,
        "actual response prefix {label}"
    );
    let first_actual = u16::from_le_bytes(actual[0][11..13].try_into().unwrap());
    let first_source = u16::from_le_bytes(bytes(&expected[0])[11..13].try_into().unwrap());
    for (index, exp) in expected.iter().enumerate() {
        let exp = bytes(exp);
        overview_compare(&actual[index], &exp, label);
        assert_eq!(
            u16::from_le_bytes(actual[index][11..13].try_into().unwrap())
                .wrapping_sub(first_actual),
            u16::from_le_bytes(exp[11..13].try_into().unwrap()).wrapping_sub(first_source),
            "relative source sequence {label}"
        );
    }
    overview_compare(actual.last().unwrap(), &bytes(&witnessed["Barrier"]), label);
}
fn display_enter(
    stream: &mut TcpStream,
    seq: &mut u16,
    owner: &str,
    mac: &str,
    clock: &Clock,
    entry: &Value,
) {
    assert_eq!(frame(stream)[..3], [1, 1, 0]);
    overview_request(stream, seq, 585, &[&[0u8; 8][..], mac.as_bytes()].concat());
    overview_request(stream, seq, 8, &[]);
    let mut roster_seen = false;
    let mut images = false;
    for _ in 0..30 {
        let f = frame(stream);
        if f[..3] == [0, 2, 0] {
            roster_seen = true;
        }
        if f[..3] == [0, 231, 6] {
            images = true;
            break;
        }
    }
    assert!(roster_seen && images, "original live C8");
    let mut mid = Vec::new();
    mid.extend((owner.len() as u32).to_le_bytes());
    mid.extend(owner.as_bytes());
    mid.extend([0]);
    mid.extend(0u32.to_le_bytes());
    mid.extend([0]);
    mid.extend(0u32.to_le_bytes());
    mid.extend(512u32.to_le_bytes());
    mid.extend([0; 526]);
    overview_request(stream, seq, 1, &mid);
    let f = frame(stream);
    assert_eq!(&f[..3], &[1, 1, 0]);
    assert_eq!(f[16], 1);
    clock
        .now
        .store(entry["Now"].as_u64().unwrap(), Ordering::SeqCst);
    assert_eq!(entry["SourceWarm"], true);
    let selection = overview_barrier(stream, seq, 4, &[0, 0], 2);
    assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    assert!(selection.iter().any(|f| f[..3] == [0, 195, 2]));
    assert!(selection.iter().any(|f| f[..3] == [0, 227, 6]));
    overview_barrier(stream, seq, 1715, &[0; 16], 1);
}

#[test]
#[ignore = "normal own warm C1468->C1469/C1470 only display CAS; Actions only"]
fn actual_csharp_own_adventure_display_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("OWN_ADVENTURE_DISPLAY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let id = source["TargetId"].as_u64().unwrap() as u16;
    let hero = source["HeroId"].as_u64().unwrap() as u16;
    let default = source["DefaultHeroId"].as_u64().unwrap() as u16;
    assert_eq!((id, hero, default), (1, 2, 3));
    let (store, mut sql) = database();
    let mut cleanup = OwnDisplayCleanup(database().1);
    let (initial, rows) = seed(&mut sql, &source);
    assert_eq!(rows.len(), 3);
    let owner = initial.account.id;
    assert!(rows.iter().all(|r| r.account_id == owner));
    assert_eq!(owner, source["Owner"].as_str().unwrap());
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let entries = source["Entries"].as_array().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    let queries = source["Queries"].as_array().unwrap();
    let previews = source["Previews"].as_array().unwrap();
    assert_eq!((cases.len(), queries.len(), previews.len()), (7, 3, 3));
    assert_eq!(
        cases
            .iter()
            .map(|c| c["Label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "set-low",
            "repeat-low",
            "set-default",
            "remove",
            "repeat-remove",
            "sql-fault",
            "persist-low"
        ]
    );
    let mut current_store = Arc::new(store);
    let (mut writes, mut failures, mut reads, mut overview_reads) = (0, 0, 0, 0);
    for (label, preview_label, first, end) in [
        ("first", "initial", 0, 6),
        ("fresh", "after-failure", 6, 7),
        ("final", "fresh-persisted", 7, 7),
    ] {
        let login = entries.iter().find(|e| e["Label"] == label).unwrap();
        let entered = entries
            .iter()
            .find(|e| e["Label"] == format!("{label}-entry"))
            .unwrap();
        clock
            .now
            .store(login["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            listener,
            Arc::new(AuthService::new(current_store.clone(), pending.clone())),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            current_store.clone(),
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
            http(auth_address, &bytes(&login["Body"])),
            bytes(&login["Response"])
        );
        let mut stream = connect(address);
        let mut seq = 0;
        let login_body: Value = serde_json::from_slice(&bytes(&login["Body"])).unwrap();
        display_enter(
            &mut stream,
            &mut seq,
            &owner,
            login_body["mac"].as_str().unwrap(),
            &clock,
            entered,
        );
        sql.query_drop("CREATE TABLE display_attempts (marker VARCHAR(32)) ENGINE=MyISAM")
            .unwrap();
        for (name, clause) in OWN_DISPLAY_TRIGGERS {
            sql.query_drop(format!("CREATE TRIGGER {name} BEFORE {clause} FOR EACH ROW BEGIN INSERT INTO display_attempts VALUES('other'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='own display never writes role/account/document'; END")).unwrap();
        }
        display_world_guard(&mut sql, false);
        let query = queries.iter().find(|q| q["Label"] == label).unwrap();
        assert_eq!(query["RawBefore"], query["RawAfter"]);
        clock
            .now
            .store(query["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let before = roster_status_transport_raw(&mut sql);
        let actual = overview_barrier(&mut stream, &mut seq, 1468, &bytes(&query["Body"]), 1);
        display_compare(&actual, query, label);
        assert_eq!(roster_status_transport_raw(&mut sql), before);
        assert_eq!(&actual[0][16..20], &[1, 1, 99, 2]);
        let chosen: Vec<i32> = actual[0][20..]
            .chunks_exact(52)
            .map(|r| i32::from_le_bytes(r[12..16].try_into().unwrap()))
            .collect();
        assert_eq!(chosen, [i32::from(default), i32::from(hero)]);
        reads += 1;
        let preview = previews
            .iter()
            .find(|p| p["Label"] == preview_label)
            .unwrap();
        assert_eq!(preview["RawBefore"], preview["RawAfter"]);
        clock
            .now
            .store(preview["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let prior = roster_status_transport_raw(&mut sql);
        let actual = overview_barrier(&mut stream, &mut seq, 1395, &bytes(&preview["Body"]), 1);
        display_compare(&actual, preview, preview_label);
        assert_eq!(
            display_profile_member(&actual[13], true),
            if label == "final" {
                i32::from(hero)
            } else {
                i32::from(default)
            }
        );
        assert_eq!(roster_status_transport_raw(&mut sql), prior);
        assert_eq!(display_attempts(&mut sql, "world"), 0);
        assert_eq!(display_attempts(&mut sql, "other"), 0);
        overview_reads += 1;
        let mut disconnected = false;
        for case in &cases[first..end] {
            let name = case["Label"].as_str().unwrap();
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let body = bytes(&case["Body"]);
            if opcode == 1469 {
                let target = i32::from_le_bytes(body[1..5].try_into().unwrap());
                assert!(chosen.contains(&target), "only actual own listed candidate");
            }
            clock
                .now
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let before = roster_status_transport_raw(&mut sql);
            let before_globals: Value = serde_json::from_str(&before.world.1).unwrap();
            assert_eq!(before.world.0, case["BeforeRevision"].as_i64().unwrap());
            assert_eq!(before_globals, case["BeforeGlobals"]);
            let old_writes = display_attempts(&mut sql, "world");
            assert_eq!(case["WorldAttempts"], 1);
            assert_eq!(case["OtherAttempts"], 0);
            if name == "sql-fault" {
                assert_eq!(case["Closed"], true);
                assert_eq!(case["RawBefore"], case["RawAfter"]);
                assert!(case["Frames"].as_array().unwrap().is_empty());
                display_world_guard(&mut sql, true);
                overview_request(&mut stream, &mut seq, opcode, &body);
                closed(&mut stream, name);
                disconnected = true;
                assert_eq!(roster_status_transport_raw(&mut sql), before);
                failures += 1;
            } else {
                let actual = overview_barrier(&mut stream, &mut seq, opcode, &body, 1);
                display_compare(&actual, case, name);
                assert_eq!(actual[0][0], 1);
                assert_eq!(actual[0][16], 1);
                if opcode == 1469 {
                    assert_eq!(actual[0].len(), 80);
                    assert_eq!(
                        i32::from_le_bytes(actual[0][36..40].try_into().unwrap()),
                        case["Member"].as_i64().unwrap() as i32
                    );
                } else {
                    assert_eq!(&actual[0][16..], &[1]);
                }
                assert_eq!(
                    display_profile_member(&actual[1], false),
                    case["Member"].as_i64().unwrap() as i32
                );
                let after = roster_status_transport_raw(&mut sql);
                display_other_equal(&before, &after);
                let after_globals: Value = serde_json::from_str(&after.world.1).unwrap();
                assert_eq!(after.world.0, before.world.0 + 1);
                assert_eq!(after.world.0, case["AfterRevision"].as_i64().unwrap());
                assert_eq!(after_globals, case["AfterGlobals"]);
                assert_eq!(
                    without_display(before_globals, &owner),
                    without_display(after_globals, &owner)
                );
                writes += 1;
            }
            assert_eq!(display_attempts(&mut sql, "world"), old_writes + 1);
            assert_eq!(display_attempts(&mut sql, "other"), 0);
        }
        cleanup.clear();
        if !disconnected {
            overview_request(&mut stream, &mut seq, 3, &[0]);
            assert_eq!(&frame(&mut stream)[..3], &[1, 3, 0]);
            closed(&mut stream, label);
        }
        game.stop();
        auth.stop();
        current_store = Arc::new(database().0);
    }
    assert_eq!((writes, failures, reads, overview_reads), (6, 1, 3, 3));
    println!(
        "NATIVE_OWN_ADVENTURE_DISPLAY_PASS writes=6 sql-failures=1 candidate-reads=3 overview-reads=3 own-only=true physical-role-account-document-unchanged=true fresh-hosts=2"
    );
}
