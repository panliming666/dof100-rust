// Independent original C134 state and deletion source parity. This test-only module uses the existing real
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
        // Actual C637 read-only barrier ensures the preceding C134 handler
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
fn role(snapshot: &Value, id: u16) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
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
fn compare_frame(actual: &[u8], source: &[u8], case: &Value) {
    assert_eq!(key(actual), key(source));
    if source[15] == 1 {
        assert_eq!(actual, source);
        return;
    }
    assert_eq!(
        dof100_wire::checksum(&source[11..]).to_le_bytes(),
        source[7..11]
    );
    let mut wanted = source.to_vec();
    wanted[11..13].copy_from_slice(&actual[11..13]);
    let crc = dof100_wire::checksum(&wanted[11..]);
    wanted[7..11].copy_from_slice(&crc.to_le_bytes());
    assert_eq!(actual, wanted, "exact original state frame {case}");
}
fn header_effect(before: &Value, after: &Value, source: &Value, strict_world: bool) {
    let (b_rev, b) = document(before);
    let (a_rev, a) = document(after);
    let (s_b_rev, s_b) = document(&source["Before"]);
    let (s_a_rev, s_a) = document(&source["After"]);
    assert_eq!(
        b, s_b,
        "same original durable mailbox before {}",
        source["Name"]
    );
    assert_eq!(
        a, s_a,
        "same original durable mailbox after {}",
        source["Name"]
    );
    assert_eq!(
        a_rev - b_rev,
        s_a_rev - s_b_rev,
        "original document revision"
    );
    if strict_world {
        for field in ["Revision", "Globals", "Accounts", "Characters"] {
            assert_eq!(
                before[field], after[field],
                "original C134 never grants or modifies world {field}"
            );
        }
        let unrelated = |v: &Value| {
            v["Documents"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["Key"] != "auction-mailbox")
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(unrelated(before), unrelated(after));
        if a_rev == b_rev {
            assert_eq!(before, after, "no save no physical edits");
        }
    } else {
        // Disconnect cleanup has independent source town state boundaries;
        // the header command still cannot grant any role or account asset.
        let id = source["Selected"].as_u64().unwrap() as u16;
        let old = role(before, id).state().unwrap();
        let new = role(after, id).state().unwrap();
        for field in ["inventory", "gold", "cera", "mail_receipts"] {
            assert_eq!(old.get(field), new.get(field));
        }
        assert_eq!(
            globals(before)["AccountFixedMaterials"],
            globals(after)["AccountFixedMaterials"]
        );
    }
}
fn globals(snapshot: &Value) -> Value {
    serde_json::from_str(snapshot["Globals"].as_str().unwrap()).unwrap()
}
fn replay_credit(sql: &mut Conn, case: &Value) {
    let id = case["Selected"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    let source_old = role(&case["Before"], id).state().unwrap();
    let source_new = role(&case["After"], id).state().unwrap();
    let mut row = role(&before, id);
    let mut state = row.state().unwrap();
    let keys = source_old
        .as_object()
        .unwrap()
        .keys()
        .chain(source_new.as_object().unwrap().keys())
        .filter(|k| source_old.get(*k) != source_new.get(*k))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    assert!(keys.contains("mail_receipts"));
    assert!(keys.contains(if case["Wallet"] == true {
        "gold"
    } else {
        "inventory"
    }));
    for key in &keys {
        assert_eq!(state.get(key), source_old.get(key));
        if let Some(v) = source_new.get(key) {
            state[key.as_str()] = v.clone();
        } else {
            state.as_object_mut().unwrap().shift_remove(key);
        }
    }
    assert_eq!(case["Before"]["Documents"], case["After"]["Documents"]);
    assert_eq!(
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap(),
        1
    );
    row.state_json = state.to_string();
    sql.query_drop("START TRANSACTION").unwrap();
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
        params! {"row"=>serde_json::to_string(&row).unwrap(),"id"=>id},
    )
    .unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev WHERE singleton=1",
        params! {"rev"=>before["Revision"].as_i64().unwrap()+1},
    )
    .unwrap();
    sql.query_drop("COMMIT").unwrap();
    assert_eq!(document(&snapshot(sql)), document(&before));
}
fn replay_external_delete(sql: &mut Conn, case: &Value) {
    let id = case["Selected"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    let old = role(&case["Before"], id);
    let actual = role(&before, id);
    assert_eq!(old.account_id, actual.account_id);
    assert_eq!(old.id, actual.id);
    assert_eq!(old.slot, actual.slot);
    assert_eq!(old.name, actual.name);
    let parse_roles = |v: &Value| {
        v["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| serde_json::from_str::<CharacterRecord>(r.as_str().unwrap()).unwrap())
            .map(|r| (r.id, r))
            .collect::<BTreeMap<_, _>>()
    };
    let source_before = parse_roles(&case["Before"]);
    let source_after = parse_roles(&case["After"]);
    assert!(!source_after.contains_key(&id));
    assert_eq!(source_after.len() + 1, source_before.len());
    for (rid, row) in &source_after {
        assert_eq!(
            serde_json::to_value(row).unwrap(),
            serde_json::to_value(source_before.get(rid).unwrap()).unwrap(),
            "source external transaction touches only synthetic deleted role"
        );
    }
    assert_eq!(case["Before"]["Accounts"], case["After"]["Accounts"]);
    assert_eq!(case["Before"]["Documents"], case["After"]["Documents"]);
    assert_eq!(
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap(),
        1
    );
    let old_globals = globals(&case["Before"]);
    let new_globals = globals(&case["After"]);
    let mut actual_globals = globals(&before);
    // Replaying a separate source storage transaction must not replace
    // unrelated native runtime fields. AradState daily random values differ
    // between independently booted servers. Only source-changed leaves are
    // replayed, each CAS-checking the exact source old value; every other
    // native leaf is preserved. The mailbox command itself is still compared
    // against exact raw native physical state before and after.
    fn apply_external_delta(actual: &mut Value, old: &Value, new: &Value, path: &str) {
        if old == new {
            return;
        }
        if let (Some(old), Some(new), Some(actual)) =
            (old.as_object(), new.as_object(), actual.as_object_mut())
        {
            let keys = old
                .keys()
                .chain(new.keys())
                .collect::<std::collections::BTreeSet<_>>();
            for key in keys {
                let child = format!("{path}/{key}");
                match (old.get(key), new.get(key)) {
                    (Some(o), Some(n)) if o != n => {
                        let value = actual.get_mut(key).unwrap_or_else(|| {
                            panic!("missing external deletion prior domain {child}")
                        });
                        apply_external_delta(value, o, n, &child);
                    }
                    (Some(o), None) => {
                        assert_eq!(
                            actual.get(key),
                            Some(o),
                            "same external deletion prior domain {child}"
                        );
                        actual.shift_remove(key);
                    }
                    (None, Some(n)) => {
                        assert_eq!(
                            actual.get(key),
                            None,
                            "same external deletion prior domain {child}"
                        );
                        actual.insert(key.clone(), n.clone());
                    }
                    _ => {}
                }
            }
        } else {
            assert_eq!(&*actual, old, "same external deletion prior domain {path}");
            println!("SOURCE_EXTERNAL_DELETION_LEAF {path} old={old} new={new}");
            *actual = new.clone();
        }
    }
    apply_external_delta(&mut actual_globals, &old_globals, &new_globals, "globals");
    sql.query_drop("START TRANSACTION").unwrap();
    sql.exec_drop(
        "DELETE FROM cn100_characters WHERE character_id=:id AND account_id=:owner",
        params! {"id"=>id,"owner"=>&actual.account_id},
    )
    .unwrap();
    assert_eq!(sql.affected_rows(), 1);
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>before["Revision"].as_i64().unwrap()+1,"globals"=>actual_globals.to_string()}).unwrap();
    sql.query_drop("COMMIT").unwrap();
    let after = snapshot(sql);
    assert_eq!(before["Accounts"], after["Accounts"]);
    assert_eq!(before["Documents"], after["Documents"]);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        1
    );
    let physical_after = parse_roles(&after);
    assert!(!physical_after.contains_key(&id));
    assert_eq!(physical_after.len() + 1, parse_roles(&before).len());
}
fn save_observed(source: &str, obs: &[Value]) {
    std::fs::write(
        std::path::Path::new(source).with_file_name("native-observed.json"),
        serde_json::to_vec_pretty(obs).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Actual source C134 header edits and real HTTP/TCP/MySQL Actions only"]
fn actual_csharp_mail_silent_through_native_tcp() {
    let source_path = std::env::var("CSHARP_MAIL_SILENT_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_MAIL_SILENT_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_mail_silent_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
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
    sql.query_drop("CREATE TABLE state_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    sql.query_drop("INSERT INTO state_write_probe VALUES(0)")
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
    let mut next_peer = 0;
    let mut cases = 0;
    let mut frames_total = 0;
    let mut rst = 0;
    let mut silent = 0;
    let mut external_delete = 0;
    let mut observed = Vec::new();
    for op in operations {
        clock.0.store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let name = op["Peer"].as_str().unwrap();
        match op["Kind"].as_str().unwrap() {
            "connect" => {
                next_peer += 1;
                assert!(
                    peers
                        .insert(name.to_owned(), Peer::connect(address, next_peer))
                        .is_none()
                );
            }
            "bind" => {
                http_login(auth_address, &decode(&op["LoginBody"]));
                peers
                    .get_mut(name)
                    .unwrap()
                    .request(585, &decode(&op["Body"]));
            }
            "prelude" => {
                let peer = peers.get_mut(name).unwrap();
                let opcode = op["Opcode"].as_u64().unwrap() as u16;
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                if matches!(opcode, 1 | 4 | 16 | 37 | 42) {
                    assert!(
                        frames.iter().any(|f| key(f) == (1, opcode) && f[16] == 1),
                        "original real phase prelude C{opcode}"
                    );
                }
            }
            "external-delete" => {
                let peer = peers.get(name).unwrap();
                let id = op["Selected"].as_u64().unwrap() as u16;
                let _gate = game.test_services.command_gate.lock().unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                replay_external_delete(&mut sql, op);
                external_delete += 1;
            }
            "silent" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.get_mut(name).unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                let before = snapshot(&mut sql);
                let opcode = op["Opcode"].as_u64().unwrap() as u16;
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>() }));
                save_observed(&source_path, &observed);
                assert!(op["Frames"].as_array().unwrap().is_empty());
                assert!(
                    frames.is_empty(),
                    "source C{opcode} selected missing role exact silence"
                );
                assert_eq!(
                    before, after,
                    "selected missing role command zero secondary physical writes"
                );
                assert_eq!(document(&before), document(&op["Before"]));
                assert_eq!(document(&after), document(&op["After"]));
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                silent += 1;
            }
            "missing-select" => {
                let peer = peers.get_mut(name).unwrap();
                let before = snapshot(&mut sql);
                let frames = peer.exchange(4, &decode(&op["Body"]));
                let after = snapshot(&mut sql);
                assert!(!frames.iter().any(|f| key(f) == (1, 4) && f[16] == 1));
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(frames.len(), wanted.len());
                for (got, want) in frames.iter().zip(wanted) {
                    compare_frame(got, &want, op);
                }
                assert_eq!(document(&before), document(&after));
                assert_eq!(document(&after), document(&op["After"]));
            }
            "credit" => {
                let _gate = game.test_services.command_gate.lock().unwrap();
                replay_credit(&mut sql, op);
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
            "state" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.get_mut(name).unwrap();
                let owner = game.test_services.online.lock().unwrap();
                if id == 0 {
                    assert!(!owner.values().any(|p| *p == peer.number));
                } else if op["Name"] == "retired-selected-owner-rejected" {
                    assert_ne!(owner.get(&id), Some(&peer.number));
                } else {
                    assert_eq!(owner.get(&id), Some(&peer.number));
                }
                drop(owner);
                let before = snapshot(&mut sql);
                let wanted_attempts = op["Attempts"].as_i64().unwrap();
                if wanted_attempts >= 0 {
                    sql.query_drop("UPDATE state_write_probe SET n=0").unwrap();
                    sql.query_drop("CREATE TRIGGER actual_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN UPDATE state_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native C134 header failure'; END IF; END").unwrap();
                }
                let frames = peer.exchange(134, &decode(&op["Body"]));
                let attempts = if wanted_attempts >= 0 {
                    sql.query_drop("DROP TRIGGER actual_state_fault").unwrap();
                    sql.query_first::<i64, _>("SELECT n FROM state_write_probe")
                        .unwrap()
                        .unwrap()
                } else {
                    -1
                };
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Attempts":attempts}));
                save_observed(&source_path, &observed);
                assert_eq!(attempts, wanted_attempts);
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(
                    frames.len(),
                    wanted.len(),
                    "source exact frame count {}",
                    op["Name"]
                );
                for (got, want) in frames.iter().zip(wanted) {
                    compare_frame(got, &want, &op["Name"]);
                }
                header_effect(&before, &after, op, true);
                cases += 1;
                frames_total += frames.len();
            }
            "rst" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let mut peer = peers.remove(name).unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                let endpoint = game
                    .test_services
                    .peer_endpoints
                    .lock()
                    .unwrap()
                    .get(&peer.number)
                    .unwrap()
                    .clone();
                let before = snapshot(&mut sql);
                sql.query_drop("CREATE TRIGGER state_rst_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN DO SLEEP(2); END IF; END").unwrap();
                peer.request(134, &decode(&op["Body"]));
                let mut blocked = false;
                for _ in 0..150 {
                    let n:u64=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap().unwrap();
                    if n > 0 {
                        blocked = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(blocked);
                socket2::SockRef::from(&peer.stream)
                    .set_linger(Some(Duration::ZERO))
                    .unwrap();
                drop(peer);
                let until = std::time::Instant::now() + Duration::from_secs(8);
                while game.test_services.online.lock().unwrap().contains_key(&id)
                    && std::time::Instant::now() < until
                {
                    std::thread::sleep(Duration::from_millis(30));
                }
                assert!(!game.test_services.online.lock().unwrap().contains_key(&id));
                assert!(endpoint.writer.retired());
                sql.query_drop("DROP TRIGGER state_rst_delay").unwrap();
                let _gate = game.test_services.command_gate.lock().unwrap();
                let after = snapshot(&mut sql);
                header_effect(&before, &after, op, false);
                observed.push(json!({"Case":"actual-header-rst","NativeBefore":before,"NativeAfter":after,"RealBlocked":blocked}));
                save_observed(&source_path, &observed);
                rst += 1;
            }
            _ => panic!("unknown source operation"),
        }
    }
    assert_eq!(cases, source["Cases"].as_u64().unwrap() as usize);
    assert_eq!(cases, 33);
    assert_eq!(silent, 4);
    assert_eq!(external_delete, 1);
    assert_eq!(rst, 1);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_MAIL_SILENT_CSHARP_PASS cases={cases} frames={frames_total} silent={silent} external_delete={external_delete} rst={rst} actual_http_tcp=true"
    );
}
