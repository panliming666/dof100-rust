use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    activity_routes::unhandled_activity,
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Real native dispatcher barrier. The previous request and its
        // common post-dispatch have run before C637 can be accepted.
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native C637 barrier missing");
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn http_login(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    reply
}
fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    let reply = http_login(auth_address, &decode(&source["LoginBody"]));
    assert_eq!(reply, decode(&source["LoginReply"]), "actual HTTP login");
    let stream = TcpStream::connect(game_address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(client.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(b"aabbccddee10");
    client.send(585, &report);
    let mut mid = 11u32.to_le_bytes().to_vec();
    mid.extend_from_slice(b"tcp_account");
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        client
            .exchange(1, &mid)
            .iter()
            .any(|frame| frame[0] == 1 && op(frame) == 1 && frame[16] == 1)
    );
    assert!(
        client
            .exchange(8, &[])
            .iter()
            .any(|frame| frame[0] == 0 && op(frame) == 2)
    );
    client
}
fn snapshot(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({
        "Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()
    })
}
fn seed(sql: &mut Conn, source: &Value) {
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let account: AccountRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{
            "id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let row: CharacterRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{
            "id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for document in initial["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:raw)",params!{
            "key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"raw"=>document["Raw"].as_str().unwrap()
        }).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{
        "revision"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()
    }).unwrap();
    assert_eq!(snapshot(sql), *initial, "exact original physical seed");
}
fn compare_frame(actual: &[u8], source: &Value) {
    let mut expected = decode(source);
    // Every actual connection frame's sequence and checksum were checked
    // independently in Client::frame. The original session has its own
    // sequence; substitute that difference only, preserving all other bytes.
    assert_eq!(actual[15], 0);
    assert_eq!(expected[15], 0);
    expected[11..13].copy_from_slice(&actual[11..13]);
    let checksum = dof100_wire::checksum(&expected[11..]);
    expected[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "actual pinned C# TCP/SQL and Rust native TCP/SQL; GitHub Actions only"]
fn actual_csharp_activity_fallback_native_tcp_and_sql() {
    const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ACTIVITY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(source["SourceCommit"], PIN);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["Sessions"].as_array().unwrap().len(), 2);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 86);

    // Guard all recognized branches: no blanket unknown-route ACK may steal
    // requests from the dedicated activity implementations.
    for id in [312u32, 389, 615, 320, 368, 851, 2107] {
        assert!(unhandled_activity(680, &id.to_le_bytes(), false).is_none());
        assert!(unhandled_activity(680, &id.to_le_bytes(), true).is_none());
    }
    for id in [313u32, 322, 601, 2557] {
        assert!(unhandled_activity(680, &id.to_le_bytes(), true).is_none());
        assert!(unhandled_activity(680, &id.to_le_bytes(), false).is_some());
    }
    for id in [368u32, 851, 2107] {
        assert!(unhandled_activity(681, &id.to_le_bytes(), false).is_none());
        assert!(unhandled_activity(681, &id.to_le_bytes(), true).is_none());
    }
    for id in [312u32, 389, 4171, 4182, 601, 2557, 4179, 2370, 2208, 2637] {
        assert!(unhandled_activity(681, &id.to_le_bytes(), true).is_none());
        assert!(unhandled_activity(681, &id.to_le_bytes(), false).is_some());
    }
    assert!(unhandled_activity(614, &[1], true).is_none());

    let database = std::env::var("RUST_ACTIVITY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_activity_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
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
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);

    let pending = Arc::new(PendingLogins::default());
    let clock = Arc::new(Clock(AtomicU64::new(
        source["Cases"][0]["Now"].as_u64().unwrap(),
    )));
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_address = game_listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        game_listener,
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
    let all_cases = source["Cases"].as_array().unwrap();
    let (mut compared, mut town, mut roster) = (0, 0, 0);
    let mut native_evidence = Vec::with_capacity(86);
    for session in source["Sessions"].as_array().unwrap() {
        let master = session["Master"].as_bool().unwrap();
        assert_eq!(session["UnknownVisible"], master);
        // Source changed its master/unknown ID over these sessions. The
        // native fallback deliberately has no dependency on those settings;
        // this does not claim that the native activity master/display exists.
        let cases: Vec<_> = all_cases
            .iter()
            .filter(|case| case["Master"] == master)
            .collect();
        assert_eq!(cases.len(), 43);
        clock
            .0
            .store(cases[0]["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let mut client = connect(auth_address, game_address, session);
        let mut selected = false;
        for case in cases {
            clock
                .0
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let current = case["Phase"] == "Town";
            if current && !selected {
                let entry = client.exchange(4, &[0, 0]);
                assert!(
                    entry
                        .iter()
                        .any(|frame| frame[0] == 1 && op(frame) == 4 && frame[16] == 1)
                );
                assert!(entry.iter().any(|frame| frame[0] == 0 && op(frame) == 23));
                selected = true;
            } else if !current && selected {
                let leave = client.exchange(7, &[]);
                assert!(
                    leave
                        .iter()
                        .any(|frame| frame[0] == 1 && op(frame) == 7 && frame[16] == 1)
                );
                selected = false;
            }
            assert_eq!(
                case["Before"], case["After"],
                "actual Source physical SQL {}",
                case["Name"]
            );
            let before = snapshot(&mut sql);
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let body = decode(&case["Body"]);
            let sequence_before = client.inbound;
            let frames = client.exchange(opcode, &body);
            let sequence_after = client.inbound;
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(
                frames.len(),
                1,
                "exact Rust fallback frame {}",
                case["Name"]
            );
            assert_eq!(expected.len(), 1, "exact Source fallback frame");
            compare_frame(&frames[0], &expected[0]);
            let after = snapshot(&mut sql);
            assert_eq!(
                after, before,
                "unhandled activity must not write any native SQL: {}",
                case["Name"]
            );
            native_evidence.push(json!({
                "Name":case["Name"],"SourceMaster":master,"Phase":case["Phase"],
                "Opcode":opcode,"Body":STANDARD.encode(&body),
                "Frames":frames.iter().map(|frame|STANDARD.encode(frame)).collect::<Vec<_>>(),
                "Before":before,"After":after,
                "SequenceBefore":sequence_before,"SequenceAfter":sequence_after
            }));
            compared += 1;
            if current {
                town += 1;
            } else {
                roster += 1;
            }
        }
        client.send(3, &[0]);
        let exit = client.frame();
        assert_eq!(exit[..3], [1, 3, 0]);
        assert_eq!(exit[16], 1);
        drop(client);
    }
    game.stop();
    auth.stop();
    assert_eq!((compared, town, roster), (86, 48, 38));
    // Preserve independently collected Rust packets and complete physical SQL
    // records for every exact request, not just the aggregated PASS marker.
    std::fs::write(
        std::env::var("RUST_ACTIVITY_EVIDENCE_JSON").expect("native evidence output path"),
        serde_json::to_vec(&json!({
            "SourceCommit":PIN,
            "RustCommit":std::env::var("RUST_COMMIT").unwrap(),
            "Complete":true,
            "Cases":native_evidence
        }))
        .unwrap(),
    )
    .unwrap();
    println!(
        "RUST_ACTIVITY_ROUTE_NATIVE_TCP_PASS cases={compared} selected={town} roster={roster} SQL=unchanged recognized-routes=preserved source={PIN}"
    );
}
