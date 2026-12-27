use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, params, prelude::Queryable};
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
                    "native roster image {stage} step{index} frame{n} expected-key={:?}",
                    &bytes(expected)[..3]
                ),
            ),
            &bytes(expected),
            &format!("native roster image {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

struct ImageFixtureCleanup {
    sql: Conn,
    done: bool,
}
impl ImageFixtureCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        self.sql
            .query_drop("DROP TRIGGER IF EXISTS roster_image_fault")?;
        self.sql
            .query_drop("DROP TABLE IF EXISTS roster_image_attempts")?;
        self.done = true;
        Ok(())
    }
}
impl Drop for ImageFixtureCleanup {
    fn drop(&mut self) {
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("roster image fixture cleanup: {error}");
        }
    }
}

#[test]
#[ignore = "real original C1724 free/existing entitlement choices, stale/SQL failures and roster/C4 relog; Actions only"]
fn actual_csharp_roster_image_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionWarm"]["RosterImageTcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        run(case);
    }
}
fn run(case: &Value) {
    let stage = case["Mode"].as_str().unwrap();
    let basic = stage == "basic";
    let (store, mut sql) = database();
    let mut cleanup = ImageFixtureCleanup {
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
    let mut compared = 0usize;
    let mut selections = 0;
    let mut exits = 0;
    let mut checkpoints = 0;
    let mut restarts = 0;
    let mut actual_attempts = 0;
    let mut expiry_waits = 0;
    let mut external_changes = 0;
    let mut foreign_swaps = 0;
    for (index, op) in case["Operations"].as_array().unwrap().iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        eprintln!(
            "NATIVE_ROSTER_IMAGE_TRACE mode={stage} step={index} kind={} label={} request-key={:?}",
            op["Kind"],
            op["Label"],
            op["Request"]
                .as_str()
                .map(|_| bytes(&op["Request"])[..3].to_vec())
        );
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
            "send" | "exchange" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], stage, index);
                }
                if request[..3] == [1, 3, 0] {
                    closed(stream, stage);
                    connection = None;
                    exits += 1;
                }
            }
            "suspend-connection" => {
                assert!(connection.is_some() && suspended.is_none());
                suspended = connection.take();
                foreign_swaps += 1;
            }
            "resume-connection" => {
                assert!(connection.is_none() && suspended.is_some());
                connection = suspended.take();
            }
            "expiry-wait" => {
                let until = op["Until"].as_i64().unwrap();
                assert_eq!(until, case["Until"].as_i64().unwrap());
                assert!(i64::try_from(op["Now"].as_u64().unwrap() / 1000).unwrap() > until);
                expiry_waits += 1;
            }
            "audit-on" => {
                sql.query_drop(
                    "CREATE TABLE roster_image_attempts (field VARCHAR(32)) ENGINE=MyISAM",
                )
                .unwrap();
            }
            "fault-on" => {
                let operation = match op["Operation"].as_str().unwrap() {
                    "insert" => "INSERT",
                    "update" => "UPDATE",
                    _ => panic!("unknown source image SQL fault"),
                };
                sql.query_drop(format!("CREATE TRIGGER roster_image_fault BEFORE {operation} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN INSERT INTO roster_image_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source roster image SQL failure'; END IF; END")).unwrap();
            }
            "fault-off" => sql
                .query_drop("DROP TRIGGER IF EXISTS roster_image_fault")
                .unwrap(),
            "external-doc" => {
                assert_eq!(op["Owner"].as_str(), Some(owner.as_str()));
                let revision = op["ExpectedRevision"].as_i64().unwrap();
                sql.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=JSON_SET(payload,:group_path,:group,:image_path,:image) WHERE document_key='auction-mailbox' AND revision=:expected",
                    params!{"group_path"=>format!("$.Festivals.{owner}.RosterImageGroup"),"group"=>op["Group"].as_u64().unwrap(),"image_path"=>format!("$.Festivals.{owner}.RosterImageNumber"),"image"=>op["Image"].as_u64().unwrap(),"expected"=>revision}).unwrap();
                assert_eq!(sql.affected_rows(), 1);
                external_changes += 1;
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
                    .query_first("SELECT COUNT(*) FROM roster_image_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    attempts,
                    op["Attempts"].as_u64().unwrap(),
                    "{stage} {label} actual SQL attempt count"
                );
                actual_attempts = attempts;
                checkpoints += 1;
            }
            kind => panic!("unexpected actual native C4 fault stage operation {kind}"),
        }
    }
    assert_eq!(selections, if stage == "expiry" { 2 } else { 1 });
    assert_eq!(actual_attempts, if basic { 2 } else { 0 });
    assert_eq!(expiry_waits, usize::from(stage == "expiry"));
    assert_eq!(external_changes, usize::from(basic));
    assert_eq!(foreign_swaps, usize::from(basic));
    assert_eq!(restarts, 1);
    assert_eq!(exits, if basic { 3 } else { 2 });
    assert!(connection.is_none() && suspended.is_none());
    assert_eq!(
        checkpoints,
        case["Operations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["Kind"] == "checkpoint")
            .count()
    );
    assert!(checkpoints >= 5);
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
        "NATIVE_ROSTER_IMAGE_CSHARP_PASS mode={stage} frames={compared} checkpoints={checkpoints} selections={selections} attempts={actual_attempts} stale={external_changes} actual-expiry={expiry_waits} source-ownership-no-grant=true actual-http-tcp=true"
    );
}
