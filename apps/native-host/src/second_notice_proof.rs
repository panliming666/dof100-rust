// Independent source C495 proof. This test-only module uses the existing real
// NativeGameServer test registry solely to present a delayed retired owner.
use super::super::{NativeGameConfig, NativeGameServer};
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
        // Actual C637 read-only barrier ensures the preceding C495 handler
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
fn compare_frame(got: &[u8], expected: &[u8], name: &Value) {
    assert_eq!(key(got), key(expected));
    assert_eq!(
        dof100_wire::checksum(&expected[11..]).to_le_bytes(),
        expected[7..11]
    );
    let mut original = expected.to_vec();
    original[11..13].copy_from_slice(&got[11..13]);
    let checksum = dof100_wire::checksum(&original[11..]);
    original[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(got, original, "exact original C495/N426 frame {name}");
}
fn character(snapshot: &Value, id: u16) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|row| row.id == id)
        .unwrap()
}
fn notice_body(snapshot: &Value, id: u16) -> Vec<u8> {
    crate::inform_notice::second_body(&character(snapshot, id)).unwrap()
}
fn assert_saved(before: &Value, after: &Value, op: &Value, id: u16) {
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + 1
    );
    assert_eq!(before["Accounts"], after["Accounts"]);
    assert_eq!(before["Globals"], after["Globals"]);
    assert_eq!(before["Documents"], after["Documents"]);
    let old = character(before, id);
    let new = character(after, id);
    let source_new = character(&op["After"], id).state().unwrap();
    let mut expected = old.state().unwrap();
    expected["inform_notice_2nd"] = source_new["inform_notice_2nd"].clone();
    assert_eq!(
        new.state().unwrap(),
        expected,
        "only the notice state changed"
    );
    let mut changed = old.clone();
    changed.state_json = new.state_json.clone();
    assert_eq!(new, changed);
    for raw in before["Characters"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        if row.id != id {
            assert!(after["Characters"].as_array().unwrap().contains(raw));
        }
    }
}
#[test]
#[ignore = "Actual pinned CSharp C495 route and real Rust HTTP/TCP/MySQL with test-only retired owner identity; Actions only"]
fn actual_csharp_second_notice_through_native_tcp() {
    let source_path = std::env::var("CSHARP_SECOND_NOTICE_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    let db = std::env::var("RUST_SECOND_NOTICE_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_second_notice_rust_")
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
    let mut faults = 0;
    let mut dead = std::collections::BTreeSet::new();
    let mut observed = Vec::new();
    fn save_observed(source: &str, observed: &[Value]) {
        let path = std::path::Path::new(source).with_file_name("native-observed.json");
        std::fs::write(path, serde_json::to_vec_pretty(observed).unwrap()).unwrap();
    }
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
                if opcode == 4 {
                    let actual = frames
                        .iter()
                        .filter(|p| key(p) == (0, 426))
                        .collect::<Vec<_>>();
                    let expected = op["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode)
                        .filter(|p| key(p) == (0, 426))
                        .collect::<Vec<_>>();
                    assert_eq!(actual.len(), 1);
                    assert_eq!(expected.len(), 1);
                    compare_frame(actual[0], &expected[0], &json!("C4 persisted N426"));
                }
                assert_owner(&game, peer, op);
            }
            "detach" => {
                let peer = peers.get(name).unwrap();
                let _gate = game.test_services.command_gate.lock().unwrap();
                let mut online = game.test_services.online.lock().unwrap();
                let old = online.remove(&(op["Selected"].as_u64().unwrap() as u16));
                if dead.contains(name) {
                    assert!(old.is_none() || old == Some(peer.number));
                } else {
                    assert_eq!(old, Some(peer.number));
                }
            }
            "notice" => {
                for (name, peer) in &mut peers {
                    if dead.contains(name.as_str()) {
                        continue;
                    }
                    for p in peer.drain_idle() {
                        assert_ne!(key(&p), (0, 426), "unexpected prior N426");
                    }
                }
                let before = snapshot(&mut sql);
                let peer = peers.get_mut(name).unwrap();
                assert_owner(&game, peer, op);
                let fault = op["DbFault"].as_bool().unwrap();
                if fault {
                    sql.query_drop("UPDATE notice_write_probe SET n=0").unwrap();
                    sql.query_drop("CREATE TRIGGER notice_world_no_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C495 native save failure'; END").unwrap();
                }
                let result = peer.exchange(495, &decode(&op["Body"]));
                let attempts = if fault {
                    sql.query_drop("DROP TRIGGER notice_world_no_write")
                        .unwrap();
                    sql.query_first("SELECT n FROM notice_write_probe").unwrap()
                } else {
                    Some(-1i64)
                };
                assert_eq!(attempts, op["Attempts"].as_i64());
                assert_owner(&game, peer, op);
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":result.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Attempts":attempts}));
                save_observed(&source_path, &observed);
                let expected = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(
                    result.len(),
                    expected.len(),
                    "exact number of source frames {}",
                    op["Name"]
                );
                for (got, want) in result.iter().zip(expected) {
                    compare_frame(got, &want, &op["Name"]);
                }
                if op["Effect"] == "save" {
                    let id = op["Selected"].as_u64().unwrap() as u16;
                    assert_saved(&before, &after, op, id);
                    assert_eq!(notice_body(&after, id), decode(&op["NewNotices"]));
                } else {
                    assert_eq!(
                        before, after,
                        "raw no-op/failure/duplicate stores {}",
                        op["Name"]
                    );
                }
                if op["Effect"] == "retired" {
                    stale += 1;
                }
                for (other, peer) in &mut peers {
                    if other != name && !dead.contains(other.as_str()) {
                        assert!(peer.drain_idle().is_empty(), "no N426 other peer {other}");
                    }
                }
                notices += 1;
            }
            "fixed-aba" => {
                let old = snapshot(&mut sql);
                let sb: Value =
                    serde_json::from_str(op["Before"]["Globals"].as_str().unwrap()).unwrap();
                let sa: Value =
                    serde_json::from_str(op["After"]["Globals"].as_str().unwrap()).unwrap();
                let owner = source["Owner"].as_str().unwrap();
                assert_eq!(
                    sb["AccountFixedMaterials"][owner]["Counts"],
                    sa["AccountFixedMaterials"][owner]["Counts"]
                );
                assert_ne!(
                    sb["AccountFixedMaterials"][owner]["Revision"],
                    sa["AccountFixedMaterials"][owner]["Revision"]
                );
                assert_eq!(
                    op["Before"]["Characters"], op["After"]["Characters"],
                    "actual source ABA preserved all role rows"
                );
                let mut global: Value =
                    serde_json::from_str(old["Globals"].as_str().unwrap()).unwrap();
                assert_eq!(
                    global["AccountFixedMaterials"][owner],
                    sb["AccountFixedMaterials"][owner]
                );
                global["AccountFixedMaterials"][owner] = sa["AccountFixedMaterials"][owner].clone();
                let rev = old["Revision"].as_i64().unwrap()
                    + op["After"]["Revision"].as_i64().unwrap()
                    - op["Before"]["Revision"].as_i64().unwrap();
                sql.exec_drop(
                    "UPDATE cn100_world SET revision=:r,globals_json=:g WHERE singleton=1",
                    params! {"r"=>rev,"g"=>global.to_string()},
                )
                .unwrap();
                assert_eq!(snapshot(&mut sql)["Characters"], old["Characters"]);
            }
            "transport" => {
                let case = source["Transport"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["Peer"] == name)
                    .unwrap();
                let id = op["Selected"].as_u64().unwrap() as u16;
                let notice = op["Id"].as_u64().unwrap() as u32;
                let peer = peers.get_mut(name).unwrap();
                let before = snapshot(&mut sql);
                assert_eq!(notice_body(&before, id), decode(&case["OldNotices"]));
                let endpoint = game
                    .test_services
                    .peer_endpoints
                    .lock()
                    .unwrap()
                    .get(&peer.number)
                    .unwrap()
                    .clone();
                let gate = game.test_services.command_gate.lock().unwrap();
                peer.request(495, &notice.to_le_bytes());
                // Hold the real command gate while the native reader consumes its
                // complete frame, then close this actual TCP peer via RST. A
                // successful new SQL write afterwards proves dispatcher ran before
                // the failed publication. No fake response or write injection.
                std::thread::sleep(Duration::from_millis(200));
                socket2::SockRef::from(&peer.stream)
                    .set_linger(Some(Duration::ZERO))
                    .unwrap();
                let dummy = TcpListener::bind("127.0.0.1:0").unwrap();
                let replacement = TcpStream::connect(dummy.local_addr().unwrap()).unwrap();
                let _dummy_server = dummy.accept().unwrap();
                let stream = std::mem::replace(&mut peer.stream, replacement);
                drop(stream);
                drop(gate);
                let until = std::time::Instant::now() + Duration::from_secs(5);
                while !endpoint.writer.retired() && std::time::Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(
                    endpoint.writer.retired(),
                    "real peer transport retired after C495"
                );
                // A fresh command-gate acquisition waits for completion/cleanup.
                let _gate = game.test_services.command_gate.lock().unwrap();
                let after = snapshot(&mut sql);
                assert_eq!(
                    notice_body(&after, id),
                    decode(&case["NewNotices"]),
                    "persisted source-equivalent value after failed real send"
                );
                if notice == 4 {
                    assert_ne!(
                        notice_body(&before, id),
                        notice_body(&after, id),
                        "new notice committed before send failure"
                    );
                } else {
                    assert_eq!(
                        notice_body(&before, id),
                        notice_body(&after, id),
                        "duplicate no changed notice"
                    );
                }
                observed.push(json!({"Case":"actual-tcp-send-fault","Peer":name,"Notice":notice,"NativeBefore":before,"NativeAfter":after,"SourceAttempted":case["Attempted"],"Retired":true}));
                save_observed(&source_path, &observed);
                dead.insert(name.to_owned());
                faults += 1;
            }
            _ => panic!("unexpected source operation"),
        }
    }
    assert_eq!(notices, source["Notices"].as_u64().unwrap() as usize);
    assert_eq!(stale, 2);
    assert_eq!(faults, 2);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_SECOND_NOTICE_CSHARP_PASS notices={notices} retired_selected={stale} transport_faults={faults} actual_http_tcp=true"
    );
}
