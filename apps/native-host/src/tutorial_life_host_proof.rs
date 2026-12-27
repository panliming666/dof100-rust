// Original tutorial actual C40/C41 resource changes, live socket and real SQL failure boundaries.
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
fn globals(snapshot: &Value) -> Value {
    serde_json::from_str(snapshot["Globals"].as_str().unwrap()).unwrap()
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
const LIFE_FIELDS: [&str; 18] = [
    "inventory",
    "gold",
    "cera",
    "equipment",
    "inventory_locks",
    "unsealed",
    "durability",
    "equipment_craft",
    "change_ability",
    "adventure_item_expiry",
    "skill_switch_cn",
    "life_fixture_unrelated",
    "spirit_stone_inventory_week",
    "raid_ticket_inventory_week",
    "pc_room_inventory_day",
    "special_item_inventory_week",
    "monday_shop_inventory_week",
    "cash_item_inventory_month",
];
fn assert_source_assets(physical: &Value, source: &Value, id: u16) {
    let actual = role(physical, id);
    let src = role(source, id);
    assert_eq!(actual.account_id, src.account_id);
    assert_eq!(actual.id, src.id);
    let a = actual.state().unwrap();
    let b = src.state().unwrap();
    for field in LIFE_FIELDS {
        assert_eq!(
            a.get(field),
            b.get(field),
            "same original physical role {id} asset {field}"
        );
    }
    let a = globals(physical);
    let b = globals(source);
    for field in [
        "AccountFixedMaterials",
        "AccountCera",
        "AccountCargoItems",
        "AccountCargoCapacity",
    ] {
        assert_eq!(
            a.get(field),
            b.get(field),
            "same actual shared asset {field}"
        );
    }
}
fn effect(before: &Value, after: &Value, op: &Value, rst: bool) {
    let id = op["Selected"].as_u64().unwrap() as u16;
    let paid = op["Paid"] == true || rst;
    if id != 0 {
        assert_source_assets(before, &op["Before"], id);
        assert_source_assets(after, &op["After"], id);
    }
    if !paid {
        assert_eq!(before, after, "source no-op life raw unchanged");
        return;
    }
    let old = role(before, id).state().unwrap();
    let new = role(after, id).state().unwrap();
    let so = role(&op["Before"], id).state().unwrap();
    let sn = role(&op["After"], id).state().unwrap();
    if !rst {
        let changed = changes(&old, &new);
        assert_eq!(
            changed,
            changes(&so, &sn),
            "source exact original state change keys"
        );
        for key in changed {
            assert_eq!(
                new.get(&key),
                sn.get(&key),
                "source exact coin write key {key}"
            );
        }
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            op["After"]["Revision"].as_i64().unwrap() - op["Before"]["Revision"].as_i64().unwrap()
        );
    }
    assert_eq!(
        before["Globals"], after["Globals"],
        "coin doesn't mutate shared account"
    );
    assert_eq!(before["Accounts"], after["Accounts"]);
    assert_eq!(before["Documents"], after["Documents"]);
    for raw in before["Characters"].as_array().unwrap() {
        let role: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        if role.id != id {
            assert!(
                after["Characters"].as_array().unwrap().contains(raw),
                "other role bytes untouched"
            );
        }
    }
}
fn save_observed(source: &str, obs: &[Value]) {
    std::fs::write(
        std::path::Path::new(source).with_file_name("native-observed.json"),
        serde_json::to_vec_pretty(obs).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Actual tutorial C40/C41 original life/coin and real HTTP/TCP/MySQL Actions only"]
fn actual_csharp_tutorial_life_host_through_native_tcp() {
    let source_path = std::env::var("CSHARP_TUTORIAL_LIFE_HOST_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_TUTORIAL_LIFE_HOST_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_tutorial_life_host_rust_")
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
    sql.query_drop("CREATE TABLE life_noop_probe(n BIGINT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    sql.query_drop("INSERT INTO life_noop_probe VALUES(0)")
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
                if matches!(opcode, 1 | 4 | 120 | 37) {
                    assert!(
                        frames.iter().any(|f| key(f) == (1, opcode) && f[16] == 1),
                        "original real phase prelude C{opcode}"
                    );
                }
            }
            "life" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.get_mut(name).unwrap();
                let owner = game.test_services.online.lock().unwrap();
                if id == 0 {
                    assert!(!owner.values().any(|p| *p == peer.number));
                } else {
                    assert_eq!(owner.get(&id), Some(&peer.number));
                }
                drop(owner);
                let before = snapshot(&mut sql);
                let guard = op["Guard"].as_bool().unwrap();
                if guard {
                    sql.query_drop("UPDATE life_noop_probe SET n=0").unwrap();
                    sql.query_drop("CREATE TRIGGER life_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE life_noop_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected native no-op life world'; END").unwrap();
                    sql.query_drop("CREATE TRIGGER life_noop_row BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN UPDATE life_noop_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected native no-op life row'; END").unwrap();
                }
                match op["Fault"].as_str().unwrap(){
                    "world"=>sql.query_drop("CREATE TRIGGER life_actual_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C41 world rollback'").unwrap(),
                    "row"=>sql.query_drop("CREATE TRIGGER life_actual_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C41 role rollback'").unwrap(),
                    ""=>{},_=>panic!("unknown source fault")
                }
                let opcode = op["Opcode"].as_u64().unwrap() as u16;
                let frames = peer.exchange(opcode, &decode(&op["Body"]));
                if op["Fault"] != "" {
                    sql.query_drop("DROP TRIGGER life_actual_fault").unwrap();
                }
                if guard {
                    sql.query_drop("DROP TRIGGER life_noop_world").unwrap();
                    sql.query_drop("DROP TRIGGER life_noop_row").unwrap();
                    assert_eq!(
                        sql.query_first::<i64, _>("SELECT n FROM life_noop_probe")
                            .unwrap()
                            .unwrap(),
                        0
                    );
                }
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>() }));
                save_observed(&source_path, &observed);
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(
                    frames.len(),
                    wanted.len(),
                    "source exact life frames {}",
                    op["Name"]
                );
                for (got, want) in frames.iter().zip(wanted) {
                    compare_frame(got, &want, &op["Name"]);
                }
                effect(&before, &after, op, false);
                cases += 1;
                frames_total += frames.len();
            }
            "reload" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let before = snapshot(&mut sql);
                let peer = peers.get_mut(name).unwrap();
                let frames = peer.exchange(37, &decode(&op["Body"]));
                let after = snapshot(&mut sql);
                let actual = frames
                    .into_iter()
                    .filter(|f| key(f) == (0, 32))
                    .collect::<Vec<_>>();
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(actual.len(), wanted.len());
                for (got, want) in actual.iter().zip(wanted) {
                    compare_frame(got, &want, op);
                }
                assert_source_assets(&before, &op["Before"], id);
                assert_source_assets(&after, &op["After"], id);
            }
            "close" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.remove(name).unwrap();
                drop(peer);
                let until = std::time::Instant::now() + Duration::from_secs(10);
                while game.test_services.online.lock().unwrap().contains_key(&id)
                    && std::time::Instant::now() < until
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(!game.test_services.online.lock().unwrap().contains_key(&id));
            }
            "rst" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let mut peer = peers.remove(name).unwrap();
                let endpoint = game
                    .test_services
                    .peer_endpoints
                    .lock()
                    .unwrap()
                    .get(&peer.number)
                    .unwrap()
                    .clone();
                let before = snapshot(&mut sql);
                sql.query_drop("CREATE TRIGGER life_actual_delay BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN DO SLEEP(2); END").unwrap();
                peer.request(41, &decode(&op["Body"]));
                let mut blocked = false;
                for _ in 0..150 {
                    let n:u64=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap().unwrap();
                    if n > 0 {
                        blocked = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(blocked, "actual native C41 world write pending");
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
                sql.query_drop("DROP TRIGGER life_actual_delay").unwrap();
                let _gate = game.test_services.command_gate.lock().unwrap();
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":"actual-C41-rst","NativeBefore":before,"NativeAfter":after,"RealBlocked":blocked}));
                save_observed(&source_path, &observed);
                effect(&before, &after, op, true);
                rst += 1;
            }
            _ => panic!("unknown source operation"),
        }
    }
    assert_eq!(cases, source["Cases"].as_u64().unwrap() as usize);
    assert_eq!(cases, 33);
    assert_eq!(rst, 1);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_TUTORIAL_LIFE_HOST_CSHARP_PASS cases={cases} frames={frames_total} rst={rst} actual_http_tcp=true"
    );
}
