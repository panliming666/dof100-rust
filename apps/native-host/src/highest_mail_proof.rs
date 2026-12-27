// Independent source level100 mailbox producer and C95 proof. This test-only module uses the existing real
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
        // Actual C637 read-only barrier ensures the preceding C95 handler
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
fn compare_frame(got: &[u8], expected: &[u8], case: &Value) {
    assert_eq!(key(got), key(expected));
    if expected[15] == 1 {
        assert_eq!(got, expected, "original compressed frame {case}");
        return;
    }
    assert_eq!(
        dof100_wire::checksum(&expected[11..]).to_le_bytes(),
        expected[7..11]
    );
    let mut reference = expected.to_vec();
    reference[11..13].copy_from_slice(&got[11..13]);
    let crc = dof100_wire::checksum(&reference[11..]);
    reference[7..11].copy_from_slice(&crc.to_le_bytes());
    assert_eq!(
        got,
        reference,
        "exact source frame {case} key {:?}",
        key(got)
    );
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
fn role(snapshot: &Value, id: u16) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
}
fn changes(before: &Value, after: &Value) -> std::collections::BTreeSet<String> {
    before
        .as_object()
        .unwrap()
        .keys()
        .chain(after.as_object().unwrap().keys())
        .filter(|key| before.get(*key) != after.get(*key))
        .cloned()
        .collect()
}
fn assert_same_asset_state(left: &Value, right: &Value) {
    for field in [
        "inventory",
        "gold",
        "cera",
        "mail_receipts",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
        "inventory_locks",
    ] {
        assert_eq!(left.get(field), right.get(field), "source physical {field}");
    }
}
fn compare_effect(before: &Value, after: &Value, op: &Value, id: u16, rst: bool) {
    let source_before = &op["Before"];
    let source_after = &op["After"];
    let old = role(before, id);
    let new = role(after, id);
    let source_old = role(source_before, id);
    let source_new = role(source_after, id);
    let old_state = old.state().unwrap();
    let new_state = new.state().unwrap();
    let source_old_state = source_old.state().unwrap();
    let source_new_state = source_new.state().unwrap();
    assert_same_asset_state(&old_state, &source_old_state);
    assert_same_asset_state(&new_state, &source_new_state);
    if !rst {
        assert_eq!(
            changes(&old_state, &new_state),
            changes(&source_old_state, &source_new_state),
            "physical changed state keys"
        );
        let mut expected = old.clone();
        expected.state_json = new.state_json.clone();
        assert_eq!(new, expected, "no hidden role column changes");
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            source_after["Revision"].as_i64().unwrap()
                - source_before["Revision"].as_i64().unwrap(),
            "source physical world revision changes"
        );
    }
    // Separate roles and shared source owner assets may not be altered by C95.
    assert_eq!(before["Accounts"], after["Accounts"]);
    let g0: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let g1: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    let s0: Value = serde_json::from_str(source_before["Globals"].as_str().unwrap()).unwrap();
    let s1: Value = serde_json::from_str(source_after["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(
        g0["AccountFixedMaterials"], g1["AccountFixedMaterials"],
        "mail not account fixed material"
    );
    assert_eq!(
        changes(&g0, &g1),
        changes(&s0, &s1),
        "global changed key set"
    );
    for key in changes(&s0, &s1) {
        assert_eq!(g1.get(&key), s1.get(&key));
    }
    for raw in before["Characters"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        if row.id != id {
            assert!(
                after["Characters"].as_array().unwrap().contains(raw),
                "foreign role physical unchanged"
            );
        }
    }
    let (before_rev, before_mail) = document(before);
    let (after_rev, after_mail) = document(after);
    let (s_before, s_before_mail) = document(source_before);
    let (s_after, s_after_mail) = document(source_after);
    assert_eq!(
        before_mail, s_before_mail,
        "source persisted mailbox prior {}",
        op["Name"]
    );
    assert_eq!(
        after_mail, s_after_mail,
        "source persisted mailbox result {}",
        op["Name"]
    );
    assert_eq!(
        after_rev - before_rev,
        s_after - s_before,
        "source document revision"
    );
    assert_eq!(
        before_mail["Festivals"], after_mail["Festivals"],
        "C95 does not grant another festival or highest letter"
    );
    if !rst && op["Taken"].as_i64().unwrap() <= 0 {
        assert_eq!(
            before["Characters"], after["Characters"],
            "no new asset on read/failure/stale"
        );
    }
}
fn replay_free(sql: &mut Conn, op: &Value) {
    let id = op["Selected"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    let source_old = role(&op["Before"], id).state().unwrap();
    let source_new = role(&op["After"], id).state().unwrap();
    let mut row = role(&before, id);
    let mut state = row.state().unwrap();
    let keys = changes(&source_old, &source_new);
    assert!(keys.contains("inventory"));
    for key in &keys {
        assert_eq!(
            state.get(key),
            source_old.get(key),
            "source external removal input field"
        );
        if let Some(value) = source_new.get(key) {
            state[key.as_str()] = value.clone();
        } else {
            state.as_object_mut().unwrap().shift_remove(key);
        }
    }
    assert_eq!(op["Before"]["Accounts"], op["After"]["Accounts"]);
    assert_eq!(op["Before"]["Documents"], op["After"]["Documents"]);
    let delta =
        op["After"]["Revision"].as_i64().unwrap() - op["Before"]["Revision"].as_i64().unwrap();
    assert_eq!(delta, 1);
    row.state_json = state.to_string();
    sql.query_drop("START TRANSACTION").unwrap();
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:r WHERE character_id=:id",
        params! {"r"=>serde_json::to_string(&row).unwrap(),"id"=>id},
    )
    .unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:v WHERE singleton=1",
        params! {"v"=>before["Revision"].as_i64().unwrap()+delta},
    )
    .unwrap();
    sql.query_drop("COMMIT").unwrap();
    // It's a real source external removal replay; C95 still fetches and
    // obeys the authoritative selected role and source lock at runtime.
    let after = snapshot(sql);
    assert_eq!(document(&after), document(&before));
    assert_same_asset_state(&role(&after, id).state().unwrap(), &source_new);
}
#[test]
#[ignore = "Actual CSharp C4 level100 deliveries then actual native C95 HTTP/TCP/MySQL Actions only"]
fn actual_csharp_highest_mail_through_native_tcp() {
    let source_path = std::env::var("CSHARP_HIGHEST_MAIL_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Deliveries"].as_array().unwrap().len(), 8);
    assert_eq!(source["Metadata"].as_array().unwrap().len(), 10);
    for m in source["Metadata"].as_array().unwrap() {
        assert_eq!(m["Range"], 65);
        assert!(m["Capacity"].as_i64().is_some_and(|v| v >= 12));
        assert_eq!(m["Separate"], false);
        assert_eq!(m["Voucher"], 0);
        assert_eq!(m["Shared"], false);
        assert_eq!(m["Durability"], 0);
    }
    let db = std::env::var("RUST_HIGHEST_MAIL_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_highest_mail_rust_")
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
    let mut next_number = 0;
    let mut claims = 0;
    let mut rst_count = 0;
    let mut frame_count = 0;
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
                next_number += 1;
                let peer = Peer::connect(address, next_number);
                assert!(peers.insert(name.to_owned(), peer).is_none());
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
                if matches!(opcode, 1 | 4) {
                    assert!(
                        frames.iter().any(|f| key(f) == (1, opcode) && f[16] == 1),
                        "actual native prelude C{opcode}"
                    );
                }
                if opcode == 7 {
                    assert!(
                        !game
                            .test_services
                            .online
                            .lock()
                            .unwrap()
                            .values()
                            .any(|p| *p == peer.number)
                    );
                }
            }
            "free" => {
                let _gate = game.test_services.command_gate.lock().unwrap();
                replay_free(&mut sql, op);
            }
            "claim" => {
                let before = snapshot(&mut sql);
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.get_mut(name).unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                if op["WorldFault"] == true {
                    sql.query_drop("CREATE TRIGGER highest_mail_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native attendance receipt world failure'").unwrap();
                }
                if op["HeaderFault"] == true {
                    sql.query_drop("CREATE TRIGGER highest_mail_header_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native attendance mail header failure'; END IF; END").unwrap();
                }
                let opcode = op["Opcode"].as_u64().unwrap() as u16;
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                if op["WorldFault"] == true {
                    sql.query_drop("DROP TRIGGER highest_mail_world_fault")
                        .unwrap();
                }
                if op["HeaderFault"] == true {
                    sql.query_drop("DROP TRIGGER highest_mail_header_fault")
                        .unwrap();
                }
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()}));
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
                compare_effect(&before, &after, op, id, false);
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                claims += 1;
                frame_count += frames.len();
            }
            "rst" => {
                let before = snapshot(&mut sql);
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
                sql.query_drop("CREATE TRIGGER highest_mail_rst_delay BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN DO SLEEP(2); END").unwrap();
                peer.request(95, &decode(&op["Body"]));
                let mut blocked = false;
                for _ in 0..150 {
                    let n:u64=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap().unwrap();
                    if n > 0 {
                        blocked = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(
                    blocked,
                    "actual native C95 world SQL blocking before real RST"
                );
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
                assert!(
                    endpoint.writer.retired(),
                    "actual failed C95 send retired socket"
                );
                sql.query_drop("DROP TRIGGER highest_mail_rst_delay")
                    .unwrap();
                let _gate = game.test_services.command_gate.lock().unwrap();
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"RealBlocked":blocked,"Retired":true}));
                save_observed(&source_path, &observed);
                compare_effect(&before, &after, op, id, true);
                rst_count += 1;
            }
            _ => panic!("unexpected source operation"),
        }
    }
    assert_eq!(claims, 25);
    assert_eq!(rst_count, 1);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_HIGHEST_MAIL_CSHARP_PASS claims={claims} frames={frame_count} rst={rst_count} actual_http_tcp=true"
    );
}
