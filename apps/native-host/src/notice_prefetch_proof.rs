// Independent source C469 proof. This test-only module uses the existing real
// NativeGameServer test registry solely to present a delayed retired owner.
use super::super::{NativeGameConfig, NativeGameServer, SharedWriter, send};
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn key(frame: &[u8]) -> (u8, u16) {
    (frame[0], u16::from_le_bytes([frame[1], frame[2]]))
}
struct Peer {
    stream: TcpStream,
    number: u32,
    outbound: u16,
    inbound: u16,
}
impl Peer {
    fn connect(address: SocketAddr, number: u32) -> Self {
        let stream = TcpStream::connect(address).unwrap();
        stream.set_nodelay(true).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut peer = Self {
            stream,
            number,
            outbound: 0,
            inbound: 0,
        };
        assert_eq!(
            key(&peer.frame().unwrap()),
            (1, 1),
            "real connection welcome"
        );
        peer
    }
    fn frame(&mut self) -> io::Result<Vec<u8>> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head)?;
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut out = vec![0; size];
        out[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut out[16..])?;
        if out[15] == 1 {
            assert_eq!(&out[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(out[11..13].try_into().unwrap()),
                self.inbound,
                "actual connection sequence"
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                dof100_wire::checksum(&out[11..]).to_le_bytes(),
                out[7..11],
                "actual frame checksum"
            );
        }
        Ok(out)
    }
    fn request(&mut self, op: u16, body: &[u8]) {
        let mut packet = vec![0; 13];
        packet[0] = 1;
        packet[1..3].copy_from_slice(&op.to_le_bytes());
        packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
        packet[11..13].copy_from_slice(&self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let check = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&check.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        self.request(op, body);
        // Actual C637 read-only barrier ensures the preceding C469 handler
        // and its common post-dispatch have completed, not just its one send.
        self.request(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame().unwrap();
            if key(&frame) == (1, 637) {
                return frames;
            }
            frames.push(frame);
        }
        panic!("actual C637 barrier missing after C{op}")
    }
    fn drain_idle(&mut self) -> Vec<Vec<u8>> {
        self.stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let mut frames = Vec::new();
        loop {
            match self.frame() {
                Ok(p) => frames.push(p),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return frames;
                }
                Err(e) => panic!("unexpected peer closure {e}"),
            }
        }
    }
}
fn snapshot(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let chars: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({"Revision":rev,"Globals":globals,"Accounts":accounts,"Characters":chars,
        "Documents":docs.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()})
}
fn seed(sql: &mut Conn, source: &Value) {
    for (ordinal, raw) in source["Accounts"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let row: AccountRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:raw)",params!{"id"=>row.id,"ordinal"=>ordinal as i32,"raw"=>raw}).unwrap();
    }
    for (ordinal, raw) in source["Characters"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let row: CharacterRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:raw)",
            params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"raw"=>raw}).unwrap();
    }
    for doc in source["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:raw)",params!{"key"=>doc["Key"].as_str().unwrap(),"rev"=>doc["Revision"].as_i64().unwrap(),"raw"=>doc["Raw"].as_str().unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:raw WHERE singleton=1",params!{"rev"=>source["Revision"].as_i64().unwrap(),"raw"=>source["Globals"].as_str().unwrap()}).unwrap();
    assert_eq!(
        &snapshot(sql),
        source,
        "exact original physical source seed"
    );
}
fn http_login(address: SocketAddr, body: &[u8]) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(stream,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    assert!(
        reply.starts_with(b"HTTP/1.1 200"),
        "real HTTP authentication"
    );
}
fn assert_owner(game: &NativeGameServer, peer: &Peer, op: &Value) {
    let id = op["Selected"].as_u64().unwrap() as u16;
    let expected = op["Current"].as_bool().unwrap();
    let online = game.test_services.online.lock().unwrap();
    if id == 0 {
        assert!(!online.values().any(|owner| *owner == peer.number));
    } else {
        assert_eq!(
            online.get(&id) == Some(&peer.number),
            expected,
            "actual live/retired owner identity"
        );
    }
}
fn compare_notice(got: &[u8], expected: &[u8], name: &Value) {
    assert_eq!(key(got), (0, 402));
    assert_eq!(&got[16..], &[0]);
    assert_eq!(
        dof100_wire::checksum(&expected[11..]).to_le_bytes(),
        expected[7..11],
        "actual source CRC"
    );
    let mut original = expected.to_vec();
    original[11..13].copy_from_slice(&got[11..13]);
    let checksum = dof100_wire::checksum(&original[11..]);
    original[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(got, original, "all original C469→N402 bytes {name}");
}
fn actual_send_fault() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    let mut probe = server.try_clone().unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut writer = SharedWriter::new(server).unwrap();
    // A real RST on the loopback peer, no fake response path. Calling the
    // very same production send helper used by C469 tests its only send
    // boundary after the original route was demonstrated through real TCP.
    socket2::SockRef::from(&client)
        .set_linger(Some(Duration::ZERO))
        .unwrap();
    drop(client);
    let mut byte = [0];
    let error = probe.read(&mut byte).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
    ));
    assert!(!writer.retired());
    assert!(send(&mut writer, 0, 402, &[0]).is_err());
    assert!(
        writer.retired(),
        "actual failed N402 send closes the shared peer writer"
    );
    assert_eq!(
        send(&mut writer, 0, 402, &[0]).unwrap_err().kind(),
        io::ErrorKind::BrokenPipe
    );
}
#[test]
#[ignore = "Actual pinned CSharp C469 route and real Rust HTTP/TCP/MySQL with test-only retired owner identity; Actions only"]
fn actual_csharp_notice_prefetch_through_native_tcp() {
    let source_path = std::env::var("CSHARP_NOTICE_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    let db = std::env::var("RUST_NOTICE_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_notice_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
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
            .db_name(Some(&db))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    sql.query_drop("CREATE TABLE notice_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    sql.query_drop("INSERT INTO notice_write_probe VALUES(0)")
        .unwrap();
    let operations = source["Operations"].as_array().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(
        operations[0]["Now"].as_u64().unwrap(),
    )));
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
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
    let mut peers = BTreeMap::<String, Peer>::new();
    let mut notices = 0;
    let mut stale = 0;
    let mut observed = Vec::new();
    for op in operations {
        clock.0.store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let name = op["Peer"].as_str().unwrap();
        match op["Kind"].as_str().unwrap() {
            "connect" => {
                let peer = Peer::connect(address, peers.len() as u32 + 1);
                assert!(peers.insert(name.to_owned(), peer).is_none());
            }
            "bind" => {
                if op["Valid"].as_bool().unwrap() {
                    http_login(auth_address, &decode(&op["LoginBody"]));
                }
                let peer = peers.get_mut(name).unwrap();
                let _ = peer.exchange(585, &decode(&op["Body"]));
            }
            "prelude" => {
                let peer = peers.get_mut(name).unwrap();
                let opcode = op["Opcode"].as_u64().unwrap() as u16;
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                if matches!(opcode, 4 | 16 | 37 | 42) {
                    assert!(
                        frames.iter().any(|p| key(p) == (1, opcode) && p[16] == 1),
                        "actual prelude C{opcode}"
                    );
                }
                assert_owner(&game, peer, op);
            }
            "detach" => {
                let peer = peers.get(name).unwrap();
                let _gate = game.test_services.command_gate.lock().unwrap();
                let mut online = game.test_services.online.lock().unwrap();
                assert_eq!(
                    online.remove(&(op["Selected"].as_u64().unwrap() as u16)),
                    Some(peer.number)
                );
                // Leaves the old actual selected session/socket intact, using
                // the same test fixture as the existing retired skill-owner
                // regression. All subsequent requests traverse real TCP.
            }
            "notice" => {
                for peer in peers.values_mut() {
                    // Town presence from preceding C4 may precede the next
                    // independent notice. No preceding N402 may be discarded.
                    for p in peer.drain_idle() {
                        assert_ne!(key(&p), (0, 402), "unexpected prior notice");
                    }
                }
                let before = snapshot(&mut sql);
                assert_eq!(op["Before"], op["After"], "source exact physical no-op");
                let peer = peers.get_mut(name).unwrap();
                assert_owner(&game, peer, op);
                let fault = op["DbFault"].as_bool().unwrap();
                if fault {
                    sql.query_drop("UPDATE notice_write_probe SET n=0").unwrap();
                    sql.query_drop("CREATE TRIGGER notice_world_no_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C469 must not attempt a native save'; END").unwrap();
                }
                let result = peer.exchange(469, &decode(&op["Body"]));
                if fault {
                    sql.query_drop("DROP TRIGGER notice_world_no_write")
                        .unwrap();
                    let attempts: Option<i64> =
                        sql.query_first("SELECT n FROM notice_write_probe").unwrap();
                    assert_eq!(attempts, Some(0), "no attempted SQL world write");
                }
                assert_owner(&game, peer, op);
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":result.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()}));
                let output =
                    std::path::Path::new(&source_path).with_file_name("native-observed.json");
                std::fs::write(output, serde_json::to_vec_pretty(&observed).unwrap()).unwrap();
                assert_eq!(
                    result.len(),
                    1,
                    "one exact N402 on original sender {}",
                    op["Name"]
                );
                compare_notice(&result[0], &decode(&op["Frame"]), &op["Name"]);
                assert_eq!(
                    before, after,
                    "C469 raw physical world/accounts/roles/documents unchanged"
                );
                if op["Selected"].as_u64().unwrap() > 0 && !op["Current"].as_bool().unwrap() {
                    stale += 1;
                }
                for (other, peer) in &mut peers {
                    if other != name {
                        assert!(
                            peer.drain_idle().is_empty(),
                            "no C469 broadcast to another actual peer {other}"
                        );
                    }
                }
                notices += 1;
            }
            _ => panic!("unexpected source operation"),
        }
    }
    assert_eq!(notices, source["Notices"].as_u64().unwrap() as usize);
    assert_eq!(
        stale, 2,
        "detached selected old peer and replaced selected owner"
    );
    let mut faults = 0;
    for case in source["Transport"].as_array().unwrap() {
        assert_eq!(case["WriteAttempts"], 1);
        assert_eq!(case["TransportFailed"], true);
        assert_eq!(case["NextRejected"], true);
        assert!(decode(&case["Prefix"]).is_empty());
        assert_eq!(case["Before"], case["After"]);
        let before = snapshot(&mut sql);
        actual_send_fault();
        assert_eq!(snapshot(&mut sql), before);
        faults += 1;
    }
    assert_eq!(faults, 2);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_NOTICE_PREFETCH_CSHARP_PASS notices={notices} retired_selected={stale} transport_faults={faults} actual_http_tcp=true zero_sql_attempt=true"
    );
}
