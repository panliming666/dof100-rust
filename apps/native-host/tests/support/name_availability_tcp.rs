use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, prelude::Queryable};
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
fn frame(stream: &mut TcpStream, context: &str) -> Vec<u8> {
    let mut header = [0u8; 16];
    stream
        .read_exact(&mut header)
        .unwrap_or_else(|e| panic!("{context} header: {e:?}"));
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream
        .read_exact(&mut frame[16..])
        .unwrap_or_else(|e| panic!("{context} body: {e:?}"));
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
        packet_support::compare(
            frame(
                stream,
                &format!(
                    "native name availability {stage} step{index} frame{n} expected-key={:?}",
                    &bytes(expected)[..3]
                ),
            ),
            &bytes(expected),
            &format!("native name availability {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

const PROBE_TRIGGERS: [&str; 4] = [
    "name_availability_world",
    "name_availability_role",
    "name_availability_doc_update",
    "name_availability_doc_insert",
];
struct ProbeCleanup {
    sql: Conn,
    done: bool,
}
impl ProbeCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        for name in PROBE_TRIGGERS {
            self.sql
                .query_drop(format!("DROP TRIGGER IF EXISTS {name}"))?;
        }
        self.sql
            .query_drop("DROP TABLE IF EXISTS name_availability_attempts")?;
        self.done = true;
        Ok(())
    }
}
impl Drop for ProbeCleanup {
    fn drop(&mut self) {
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("name availability fixture cleanup: {error}");
        }
    }
}
#[test]
#[ignore = "real original C684 all ordinary list/selected state, wrong length/repeat, zero SQL and relog; Actions only"]
fn actual_csharp_name_availability_native_tcp() {
    let source = source();
    let case = &source["Game"]["SelectionWarm"]["NameAvailabilityTcpCase"];
    let (store, mut sql) = database();
    let mut cleanup = ProbeCleanup {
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
    let mut compared = 0;
    let mut checkpoints = 0;
    let mut selections = 0;
    let mut connects = 0;
    let mut https = 0;
    let mut exits = 0;
    let mut restarts = 0;
    let mut unbound_close = 0;
    let mut successful = 0;
    let mut duplicate_queries = 0;
    let mut expiry_waits = 0;
    let mut rejected = 0;
    let mut probe_before: Option<(String, i64, Value, Vec<String>, Value)> = None;
    let mut probes = std::collections::BTreeSet::new();
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        eprintln!(
            "NATIVE_NAME_AVAILABILITY_TRACE step={index} kind={} label={} probe={}",
            op["Kind"], op["Label"], op["Probe"]
        );
        match op["Kind"].as_str().unwrap() {
            "http" => {
                https += 1;
                assert_eq!(
                    http(auth_address, &bytes(&op["Body"])),
                    bytes(&op["Response"])
                );
            }
            "connect" => {
                let mut stream = connect(address);
                compared += compare(&mut stream, &op["Responses"], "status", index);
                connection = Some(stream);
                connects += 1;
            }
            "exchange" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if let Some(label) = op["Probe"].as_str() {
                    assert!(probes.insert(label.to_owned()));
                    if label == "full-name-matrix" {
                        assert!(
                            i64::try_from(op["Now"].as_u64().unwrap() / 1000).unwrap()
                                < case["Until"].as_i64().unwrap()
                        );
                    }
                    if label == "actual-reservation-expired" {
                        assert!(
                            i64::try_from(op["Now"].as_u64().unwrap() / 1000).unwrap()
                                > case["Until"].as_i64().unwrap()
                        );
                    }
                    let mut at = 0;
                    let mut name_requests = Vec::new();
                    let mut keys = Vec::new();
                    while at < request.len() {
                        let len = u32::from_le_bytes(request[at + 3..at + 7].try_into().unwrap())
                            as usize;
                        assert!(len >= 13 && at + len <= request.len());
                        let frame = &request[at..at + len];
                        let key = u16::from_le_bytes(frame[1..3].try_into().unwrap());
                        keys.push(key);
                        if key == 684 {
                            name_requests.push(frame);
                        }
                        at += len;
                    }
                    let cases = op["Cases"].as_array().unwrap();
                    assert_eq!(name_requests.len(), cases.len());
                    let mut expected_keys = Vec::new();
                    if label.ends_with("-bound-before-roster") {
                        expected_keys.push(585);
                    }
                    expected_keys.extend(std::iter::repeat_n(684, cases.len()));
                    expected_keys.push(469);
                    assert_eq!(keys, expected_keys);
                    let frames = op["Responses"].as_array().unwrap();
                    assert_eq!(frames.len(), cases.len() + 1);
                    for (i, (case, frame)) in cases.iter().zip(frames).enumerate() {
                        assert_eq!(
                            &name_requests[i][13..],
                            bytes(&case["Body"]).as_slice(),
                            "{label} exact source name body {}",
                            case["Name"]
                        );
                        if case["Repeat"] == true {
                            assert!(i > 0);
                            assert_eq!(name_requests[i], name_requests[i - 1]);
                            duplicate_queries += 1;
                        }
                        let p = bytes(frame);
                        assert_eq!(&p[..3], &[1, 172, 2]);
                        if case["Allowed"] == true {
                            assert_eq!(&p[16..], &[1]);
                            successful += 1;
                        } else {
                            assert_eq!(&p[16..], &[0, 1, 0]);
                            rejected += 1;
                        }
                    }
                    let barrier = bytes(frames.last().unwrap());
                    assert_eq!(&barrier[..3], &[0, 146, 1]);
                }
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                compared += compare(stream, &op["Responses"], "status", index);
                if request[..3] == [1, 3, 0] {
                    closed(stream, "name availability");
                    connection = None;
                    exits += 1;
                }
            }
            "expiry-wait" => {
                let until = op["Until"].as_i64().unwrap();
                assert_eq!(until, case["Until"].as_i64().unwrap());
                assert!(i64::try_from(op["Now"].as_u64().unwrap() / 1000).unwrap() > until);
                expiry_waits += 1;
            }
            "client-close" => {
                drop(connection.take().unwrap());
                std::thread::sleep(Duration::from_millis(100));
                unbound_close += 1;
            }
            "audit-on" => sql
                .query_drop(
                    "CREATE TABLE name_availability_attempts (field VARCHAR(32)) ENGINE=MyISAM",
                )
                .unwrap(),
            "probe-on" => {
                for (name, table, verb) in [
                    ("name_availability_world", "cn100_world", "UPDATE"),
                    ("name_availability_role", "cn100_characters", "UPDATE"),
                    ("name_availability_doc_update", "cn100_documents", "UPDATE"),
                    ("name_availability_doc_insert", "cn100_documents", "INSERT"),
                ] {
                    sql.query_drop(format!("CREATE TRIGGER {name} BEFORE {verb} ON {table} FOR EACH ROW BEGIN INSERT INTO name_availability_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native C684 may not attempt a save'; END")).unwrap();
                }
            }
            "probe-off" => {
                for name in PROBE_TRIGGERS {
                    sql.query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
                        .unwrap();
                }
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
                let label = op["Label"].as_str().unwrap();
                let snapshot = store.account_snapshot(&owner).unwrap();
                assert_eq!(
                    snapshot.revision,
                    op["Revision"].as_i64().unwrap(),
                    "{label} physical revision"
                );
                assert_eq!(snapshot.globals, op["Globals"], "{label} physical globals");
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
                    equal(row, expected, &format!("C684 {label} actual role"));
                }
                if snapshot.revision == initial.revision {
                    assert_eq!(rows, initial_rows, "{label} actual no-write raw role");
                }
                let docs:Vec<(String,i64,String)>=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let documents=Value::Array(docs.into_iter().map(|(key,revision,raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect());
                assert_eq!(
                    documents, op["Documents"],
                    "{label} actual complete documents"
                );
                let attempts: u64 = sql
                    .query_first("SELECT COUNT(*) FROM name_availability_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(attempts, 0, "{label} C684 attempted actual SQL");
                assert_eq!(op["Attempts"], 0);
                if let Some(name) = label.strip_suffix("-before") {
                    assert!(probe_before.is_none());
                    probe_before = Some((
                        name.to_owned(),
                        snapshot.revision,
                        snapshot.globals,
                        raw,
                        documents,
                    ));
                } else if let Some(name) = label.strip_suffix("-after") {
                    let old = probe_before.take().unwrap();
                    assert_eq!(
                        old,
                        (
                            name.to_owned(),
                            snapshot.revision,
                            snapshot.globals,
                            raw,
                            documents
                        ),
                        "{label} C684 exact raw physical no write"
                    );
                }
                checkpoints += 1;
            }
            kind => panic!("unexpected source name availability operation {kind}"),
        }
    }
    assert!(connection.is_none() && probe_before.is_none());
    assert_eq!(
        (https, connects, selections, exits, restarts, unbound_close),
        (3, 4, 1, 3, 1, 1)
    );
    assert_eq!((probes.len(), successful, rejected), (13, 24, 30));
    assert_eq!(
        checkpoints,
        operations
            .iter()
            .filter(|o| o["Kind"] == "checkpoint")
            .count()
    );
    assert!(checkpoints >= 30);
    assert_eq!((duplicate_queries, expiry_waits), (1, 1));
    let reserved_owner = case["ReservedOwner"].as_str().unwrap();
    let reserved_initial = initial_rows
        .iter()
        .find(|r| r.account_id == reserved_owner && r.name == "CaseName")
        .unwrap();
    let final_reserved = store
        .characters(reserved_owner)
        .unwrap()
        .into_iter()
        .find(|r| r.id == reserved_initial.id)
        .unwrap();
    assert_eq!(
        &final_reserved, reserved_initial,
        "old reservation physical archive is not pruned/modified by name check"
    );
    let final_snapshot = store.account_snapshot(&owner).unwrap();
    assert_eq!(
        final_snapshot.revision,
        case["AfterRevision"].as_i64().unwrap()
    );
    assert_eq!(final_snapshot.globals, case["AfterGlobals"]);
    auth.stop();
    game.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_NAME_AVAILABILITY_CSHARP_TCP_PASS probes={} success={successful} rejected={rejected} frames={compared} checkpoints={checkpoints} actual-sql-attempts=0 before-bind=true bound-before-roster=true selected-query=true actual-expiry=true raw-codec=true repeated-seq=true raw-no-write=true fresh-host=true actual-http-tcp=true",
        probes.len()
    );
}
