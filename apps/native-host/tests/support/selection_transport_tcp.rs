use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer, login_body},
    store::CharacterRecord,
};
use mysql::prelude::Queryable;
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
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
fn config() -> NativeGameConfig {
    NativeGameConfig {
        public_address: Ipv4Addr::LOCALHOST,
        relay_port: 20181,
        roster_slots: 50,
    }
}
fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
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
fn read_frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut header = [0u8; 16];
    stream.read_exact(&mut header).unwrap();
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream.read_exact(&mut frame[16..]).unwrap();
    frame
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn send_fragments(stream: &mut TcpStream, operation: &Value) -> Vec<u8> {
    let request = bytes(&operation["Request"]);
    let fragments = operation["Fragments"].as_array().unwrap();
    let mut offset = 0;
    for size in fragments {
        let size = size.as_u64().unwrap() as usize;
        assert!(size > 0 && offset + size <= request.len());
        stream.write_all(&request[offset..offset + size]).unwrap();
        offset += size;
        if offset < request.len() {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(offset, request.len());
    request
}
fn terminal(stream: &mut TcpStream) {
    let mut byte = [0];
    match stream.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("partial/invalid connection must retire without a S2C frame: {other:?}"),
    }
}
fn compare_frames(stream: &mut TcpStream, source: &Value, index: usize) -> usize {
    let frames = source.as_array().unwrap();
    for (frame, expected) in frames.iter().enumerate() {
        packet_support::compare(
            read_frame(stream),
            &bytes(expected),
            &format!("native transport source operation {index} frame {frame}"),
        );
    }
    frames.len()
}

#[test]
#[ignore = "actual original and native loopback fragmented C4/two roles, partial closes and bounded frame lengths; GitHub Actions only"]
fn actual_csharp_fragmented_and_half_native_tcp() {
    run(false);
}

#[test]
#[ignore = "actual original long partial read versus native bounded partial read; deliberate difference and legitimate pending grant recovery; GitHub Actions only"]
fn actual_native_long_partial_read_deadline_guard() {
    run(true);
}

fn run(long: bool) {
    let source = source();
    let case = &source["Game"]["SelectionWarm"][if long {
        "TransportLongPartialCase"
    } else {
        "TransportTcpCase"
    }];
    let (store, mut sql) = database();
    let (initial, initial_rows) = seed(&mut sql, case);
    assert_eq!(initial.characters.len(), 1);
    assert_eq!(
        initial_rows
            .iter()
            .filter(|row| row.account_id == "transport_peer")
            .count(),
        1
    );
    let owner = &initial.account.id;
    let store = Arc::new(store);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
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
        Arc::clone(&store),
        pending,
        config(),
        clock.clone(),
    )
    .unwrap();
    let mut connection: Option<TcpStream> = None;
    let mut suspended: Option<TcpStream> = None;
    let mut partial_since: Option<Instant> = None;
    let mut compared = 0;
    let mut connections = 0u32;
    let mut verified_http = 0;
    let mut checkpoints = 0;
    let mut selections = 0;
    let mut exits = 0;
    let mut bad = Vec::new();
    let mut valid_split = 0;
    let mut deadline_difference = 0;
    for (index, op) in case["Operations"].as_array().unwrap().iter().enumerate() {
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
                verified_http += 1;
            }
            "connect" => {
                let mut stream = connect(address);
                connections += 1;
                compared += compare_frames(&mut stream, &op["Responses"], index);
                connection = Some(stream);
            }
            "send" | "exchange" => {
                let stream = connection.as_mut().unwrap();
                let request = send_fragments(stream, op);
                assert!(op["Fragments"].as_array().unwrap().len() >= 13);
                if op["Responses"].is_array() {
                    compared += compare_frames(stream, &op["Responses"], index);
                }
                match &request[..3] {
                    [1, 4, 0] => selections += 1,
                    [1, 3, 0] => {
                        terminal(stream);
                        connection = None;
                        exits += 1;
                    }
                    _ => {}
                }
            }
            "suspend-connection" => {
                assert!(suspended.is_none());
                suspended = connection.take();
            }
            "owner-swap" => {
                assert!(connection.is_some() && suspended.is_some());
                std::mem::swap(&mut connection, &mut suspended);
            }
            "resume-connection" => {
                assert!(connection.is_none());
                connection = suspended.take();
            }
            "split-prefix" => {
                assert!(partial_since.is_none());
                partial_since = Some(Instant::now());
                let request = send_fragments(connection.as_mut().unwrap(), op);
                assert!(request.len() < 13, "actual incomplete native header");
            }
            "split-finish" => {
                assert!(!long);
                let started = partial_since.take().unwrap();
                std::thread::sleep(Duration::from_millis(1200).saturating_sub(started.elapsed()));
                let stream = connection.as_mut().unwrap();
                send_fragments(stream, op);
                compared += compare_frames(stream, &op["Responses"], index);
                valid_split += 1;
            }
            "bad-close" => {
                assert!(!long);
                let stream = connection.as_mut().unwrap();
                send_fragments(stream, op);
                if let Err(error) = stream.shutdown(Shutdown::Write) {
                    assert!(matches!(
                        error.kind(),
                        io::ErrorKind::NotConnected | io::ErrorKind::ConnectionReset
                    ));
                }
                terminal(stream);
                connection = None;
                bad.push(op["Label"].as_str().unwrap());
            }
            "long-split-finish" => {
                assert!(long);
                let started = partial_since.take().unwrap();
                let elapsed = Duration::from_millis(op["Elapsed"].as_u64().unwrap());
                assert!(elapsed >= Duration::from_millis(5500));
                // The source has no independent 5-second partial-frame read
                // deadline. Rust intentionally retains its bounded read.
                // The old connection must not have consumed the HTTP grant.
                std::thread::sleep(
                    (elapsed + Duration::from_millis(100)).saturating_sub(started.elapsed()),
                );
                terminal(connection.as_mut().unwrap());
                drop(connection.take());
                let mut replacement = connect(address);
                connections += 1;
                let welcome = read_frame(&mut replacement);
                assert_eq!(&welcome[..3], &[1, 1, 0]);
                assert_eq!(&welcome[16..], &login_body(connections, &config()));
                assert_eq!(
                    dof100_wire::checksum(&welcome[11..]),
                    u32::from_le_bytes(welcome[7..11].try_into().unwrap())
                );
                // Only the same original, still-pending approved login is
                // retried on a new connection with a complete report.
                let full = bytes(&op["FullRequest"]);
                replacement.write_all(&full).unwrap();
                compared += compare_frames(&mut replacement, &op["Responses"], index);
                connection = Some(replacement);
                deadline_difference += 1;
            }
            "transport-checkpoint" => {
                let snapshot = store.account_snapshot(owner).unwrap();
                assert_eq!(snapshot.revision, initial.revision);
                assert_eq!(snapshot.revision, op["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, initial.globals);
                assert_eq!(snapshot.globals, op["Globals"]);
                let raw: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
                    .unwrap();
                let rows: Vec<CharacterRecord> = raw
                    .iter()
                    .map(|row| serde_json::from_str(row).unwrap())
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(op["Rows"].clone()).unwrap();
                assert_eq!(rows, initial_rows);
                for (row, expected) in rows.iter().zip(&expected) {
                    equal(row, expected, "transport actual physical rows");
                }
                assert_eq!(rows.len(), expected.len());
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(Value::Array(docs), op["Documents"]);
                assert_eq!(op["Documents"], case["DocumentsBefore"]);
                checkpoints += 1;
            }
            kind => panic!("unexpected native transport trace {kind}"),
        }
    }
    assert!(connection.is_none() && suspended.is_none() && partial_since.is_none());
    if long {
        assert_eq!(
            (
                connections,
                verified_http,
                selections,
                exits,
                checkpoints,
                deadline_difference
            ),
            (3, 2, 1, 2, 2, 1)
        );
        assert!(bad.is_empty());
        println!(
            "NATIVE_SELECTION_TRANSPORT_LONG_PARTIAL_DIFFERENCE_PASS source-accepts-long=true native-bounded-close=true same-approved-grant-recovery=true checkpoints={checkpoints} frames={compared} not-full-parity=true"
        );
    } else {
        assert_eq!(
            (
                connections,
                verified_http,
                selections,
                exits,
                checkpoints,
                valid_split
            ),
            (8, 3, 3, 3, 6, 1)
        );
        assert_eq!(
            bad,
            [
                "half-header",
                "half-body",
                "length-below-header",
                "length-over-limit",
                "invalid-checksum"
            ]
        );
        println!(
            "NATIVE_SELECTION_TRANSPORT_TCP_CSHARP_PASS fragmented=true two-owners=true partial-close=true length-bounds=true pending-unconsumed=true checkpoints={checkpoints} frames={compared}"
        );
    }
    game.stop();
    auth.stop();
}
