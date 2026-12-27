// Independent source C96 proof. This test-only module uses the existing real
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
        // Actual C637 read-only barrier ensures the preceding C96 handler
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
    let crc = dof100_wire::checksum(&original[11..]);
    original[7..11].copy_from_slice(&crc.to_le_bytes());
    assert_eq!(got, original, "exact original C96 frame {name}");
}
fn document(snapshot: &Value) -> (i64, Value) {
    let raw = snapshot["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    (
        raw["Revision"].as_i64().unwrap(),
        serde_json::from_str(raw["Raw"].as_str().unwrap()).unwrap(),
    )
}
fn other_physical(before: &Value, after: &Value) {
    for field in ["Revision", "Globals", "Accounts", "Characters"] {
        assert_eq!(
            before[field], after[field],
            "C96 did not mutate world/roles/accounts"
        );
    }
    let others = |v: &Value| {
        v["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["Key"] != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(others(before), others(after), "unrelated documents");
}
fn force_fault(packets: &[crate::town_entry::EntryPacket], source: &Value) {
    let failure = source["FailAt"].as_u64().unwrap() as usize;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let (server, _) = listener.accept().unwrap();
    let mut probe = server.try_clone().unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut writer = SharedWriter::new(server).unwrap();
    for (i, p) in packets.iter().enumerate().take(failure) {
        send(&mut writer, p.class, p.opcode, &p.body).unwrap();
        let mut head = [0; 16];
        client.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        let mut raw = vec![0; len];
        raw[..16].copy_from_slice(&head);
        client.read_exact(&mut raw[16..]).unwrap();
        compare_frame(
            &raw,
            &decode(&source["Prefix"][i]),
            &json!("real sent prefix before fault"),
        );
    }
    let attempted = decode(&source["Attempted"]);
    let p = &packets[failure];
    assert_eq!((p.class, p.opcode), key(&attempted));
    assert_eq!(&p.body, &attempted[16..]);
    socket2::SockRef::from(&client)
        .set_linger(Some(Duration::ZERO))
        .unwrap();
    drop(client);
    let mut byte = [0];
    assert!(matches!(
        probe.read(&mut byte).unwrap_err().kind(),
        io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
    ));
    assert!(send(&mut writer, p.class, p.opcode, &p.body).is_err());
    assert!(writer.retired());
    if let Some(next) = packets.get(failure + 1) {
        assert_eq!(
            send(&mut writer, next.class, next.opcode, &next.body)
                .unwrap_err()
                .kind(),
            io::ErrorKind::BrokenPipe
        );
    }
}
fn fault_on(sql: &mut Conn) {
    sql.query_drop("UPDATE notice_write_probe SET n=0").unwrap();
    sql.query_drop("CREATE TRIGGER inbox_write_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF OLD.document_key='auction-mailbox' THEN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native C96 header save failure'; END IF; END").unwrap();
}
fn fault_off(sql: &mut Conn) -> i64 {
    sql.query_drop("DROP TRIGGER inbox_write_fault").unwrap();
    sql.query_first("SELECT n FROM notice_write_probe")
        .unwrap()
        .unwrap()
}
#[test]
#[ignore = "Actual pinned CSharp C96 route and real Rust HTTP/TCP/MySQL with test-only retired owner identity; Actions only"]
fn actual_csharp_receipt_lexical_through_native_tcp() {
    let source_path = std::env::var("CSHARP_RECEIPT_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    let db = std::env::var("RUST_RECEIPT_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_receipt_rust_")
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
    let mut opens = 0;
    let mut retired = 0;
    let mut transports = 0;
    let mut observed = Vec::new();
    fn save_observed(source: &str, observed: &[Value]) {
        std::fs::write(
            std::path::Path::new(source).with_file_name("native-observed.json"),
            serde_json::to_vec_pretty(observed).unwrap(),
        )
        .unwrap();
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
                if op["DbFault"] == true {
                    fault_on(&mut sql);
                }
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                if op["DbFault"] == true {
                    assert!(fault_off(&mut sql) >= 1, "real C4 header repair save fault");
                }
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
                assert_eq!(
                    game.test_services
                        .online
                        .lock()
                        .unwrap()
                        .remove(&(op["Selected"].as_u64().unwrap() as u16)),
                    Some(peer.number)
                );
            }
            "open" => {
                for peer in peers.values_mut() {
                    for p in peer.drain_idle() {
                        assert_ne!(key(&p), (1, 96));
                        assert_ne!(key(&p), (0, 97));
                    }
                }
                let before = snapshot(&mut sql);
                let peer = peers.get_mut(name).unwrap();
                assert_owner(&game, peer, op);
                let fault = op["DbFault"].as_bool().unwrap();
                if fault {
                    fault_on(&mut sql);
                }
                let frames = peer.exchange(96, &decode(&op["Body"]));
                let attempts = if fault { fault_off(&mut sql) } else { -1 };
                assert_eq!(
                    attempts,
                    op["Attempts"].as_i64().unwrap(),
                    "actual SQL write attempts"
                );
                assert_owner(&game, peer, op);
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Attempts":attempts}));
                save_observed(&source_path, &observed);
                let expected = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(
                    frames.len(),
                    expected.len(),
                    "source frame count {}",
                    op["Name"]
                );
                for (got, want) in frames.iter().zip(expected) {
                    compare_frame(got, &want, &op["Name"]);
                }
                other_physical(&before, &after);
                let (rev_before, doc_before) = document(&before);
                let (rev_after, doc_after) = document(&after);
                let (src_before, src_doc_before) = document(&op["Before"]);
                let (src_after, src_doc_after) = document(&op["After"]);
                assert_eq!(
                    doc_before, src_doc_before,
                    "source physical mailbox before {}",
                    op["Name"]
                );
                assert_eq!(
                    doc_after, src_doc_after,
                    "source physical mailbox after {}",
                    op["Name"]
                );
                assert_eq!(
                    rev_after - rev_before,
                    src_after - src_before,
                    "source document revisions"
                );
                if op["Effect"] != "save" {
                    assert_eq!(
                        before, after,
                        "source read/failure complete raw physical no-op"
                    );
                }
                for (other, peer) in &mut peers {
                    if other != name {
                        assert!(peer.drain_idle().is_empty(), "no C96 other-peer sends");
                    }
                }
                if op["Selected"].as_u64().unwrap() > 0 && !op["Current"].as_bool().unwrap() {
                    retired += 1;
                }
                opens += 1;
            }
            "credit" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let current = snapshot(&mut sql);
                let raw_row = |s: &Value| -> CharacterRecord {
                    s["Characters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| {
                            serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap()
                        })
                        .find(|row| row.id == id)
                        .unwrap()
                };
                let source_before = raw_row(&op["Before"]);
                let source_after = raw_row(&op["After"]);
                let previous = source_before.state().unwrap();
                let next = source_after.state().unwrap();
                let mut physical = raw_row(&current);
                let mut state = physical.state().unwrap();
                let keys = previous
                    .as_object()
                    .unwrap()
                    .keys()
                    .chain(next.as_object().unwrap().keys())
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>();
                let mut changed = Vec::new();
                for key in keys {
                    if previous.get(&key) == next.get(&key) {
                        continue;
                    }
                    assert!(
                        matches!(key.as_str(), "gold" | "mail_receipts" | "inventory"),
                        "unexpected source credit mutation {key}"
                    );
                    assert_eq!(
                        state.get(&key),
                        previous.get(&key),
                        "same source grant field input {key}"
                    );
                    if let Some(value) = next.get(&key) {
                        state[key.as_str()] = value.clone();
                    } else {
                        state.as_object_mut().unwrap().shift_remove(&key);
                    }
                    changed.push(key);
                }
                assert!(changed.iter().any(|key| key == "mail_receipts"));
                assert!(changed.iter().any(|key| key
                    == if op["Wallet"] == true {
                        "gold"
                    } else {
                        "inventory"
                    }));
                assert_eq!(op["Before"]["Accounts"], op["After"]["Accounts"]);
                assert_eq!(op["Before"]["Documents"], op["After"]["Documents"]);
                assert_eq!(
                    serde_json::from_str::<Value>(op["Before"]["Globals"].as_str().unwrap())
                        .unwrap(),
                    serde_json::from_str::<Value>(op["After"]["Globals"].as_str().unwrap())
                        .unwrap(),
                    "real source grant did not change shared pool"
                );
                let delta = op["After"]["Revision"].as_i64().unwrap()
                    - op["Before"]["Revision"].as_i64().unwrap();
                assert_eq!(delta, 1);
                physical.state_json = state.to_string();
                if op["EscapedPhysical"] == true {
                    assert!(!source_after.state_json.contains("\"mail_receipts\""));
                    physical.state_json = physical
                        .state_json
                        .replace("\"mail_receipts\"", "\"mail_\\u0072eceipts\"");
                    assert!(!physical.state_json.contains("\"mail_receipts\""));
                }
                // Replay only the physical fields from the real source
                // ReceiveMail commit. It is an external durable writer in
                // this isolated schema, not a fabricated C96 reply/grant.
                let gate = game.test_services.command_gate.lock().unwrap();
                sql.query_drop("START TRANSACTION").unwrap();
                sql.exec_drop(
                    "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
                    params! {"row"=>serde_json::to_string(&physical).unwrap(),"id"=>id},
                )
                .unwrap();
                sql.exec_drop(
                    "UPDATE cn100_world SET revision=:rev WHERE singleton=1",
                    params! {"rev"=>current["Revision"].as_i64().unwrap()+delta},
                )
                .unwrap();
                sql.query_drop("COMMIT").unwrap();
                drop(gate);
                let snap = store.account_snapshot(&physical.account_id).unwrap();
                let stored = snap.characters.iter().find(|r| r.id == id).unwrap();
                assert_eq!(stored.state_json, physical.state_json);
                assert_eq!(
                    crate::selection_switch::source_selected_runtime(&snap, stored)
                        .unwrap()
                        .state_json
                        .contains("\"mail_receipts\""),
                    op["LogicalLiteral"].as_bool().unwrap()
                );
                observed.push(json!({"Case":"actual-source-external-credit","Source":op,"NativeAfter":snapshot(&mut sql),"Changed":changed}));
                save_observed(&source_path, &observed);
            }
            "transport" => {
                let source_case = source["Transport"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["Peer"] == name)
                    .unwrap();
                let peer = peers.get(name).unwrap();
                let id = op["Selected"].as_u64().unwrap() as u16;
                let _gate = game.test_services.command_gate.lock().unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                let before = snapshot(&mut sql);
                let owner = source["Owner"].as_str().unwrap();
                let snap = store.account_snapshot(owner).unwrap();
                let row = snap.characters.iter().find(|r| r.id == id).unwrap();
                let mut shared = game.test_services.auction.lock().unwrap();
                let mut pending = game.test_services.pending_mail_headers.lock().unwrap();
                let packets = crate::mailbox_commands::execute_shared(
                    &store,
                    Some(row),
                    96,
                    &[],
                    (op["Now"].as_u64().unwrap() / 1000) as i64,
                    &mut shared,
                    &mut pending,
                )
                .unwrap();
                assert_eq!(packets.len(), 3);
                force_fault(&packets, source_case);
                let after = snapshot(&mut sql);
                assert_eq!(before, after);
                observed.push(json!({"Case":"real writer failure","Source":source_case,"NativeBefore":before,"NativeAfter":after}));
                save_observed(&source_path, &observed);
                transports += 1;
            }
            _ => panic!("unknown source op"),
        }
    }
    assert_eq!(opens, source["Notices"].as_u64().unwrap() as usize);
    assert_eq!(retired, 0);
    assert_eq!(transports, 3);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_RECEIPT_CSHARP_PASS opens={opens} retired_selected={retired} transport_faults={transports} actual_http_tcp=true"
    );
}
