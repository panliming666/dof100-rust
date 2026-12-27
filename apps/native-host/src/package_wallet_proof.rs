// Source C510 fixed package ordinary wallet and old selected fixed-token parity through real host.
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
    fn exchange_observed(&mut self, op: u16, body: &[u8]) -> io::Result<Vec<Vec<u8>>> {
        self.stream
            .set_read_timeout(Some(Duration::from_secs(15)))?;
        self.request(op, body);
        self.request(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame()?;
            if key(&frame) == (1, 637) {
                return Ok(frames);
            }
            frames.push(frame);
        }
        Err(io::Error::other("actual native barrier missing"))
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
fn globals(snapshot: &Value) -> Value {
    serde_json::from_str(snapshot["Globals"].as_str().unwrap()).unwrap()
}
fn frame_eq(actual: &[u8], source: &[u8]) -> bool {
    if key(actual) != key(source) {
        return false;
    }
    if source[15] == 1 {
        return actual == source;
    }
    assert_eq!(
        dof100_wire::checksum(&source[11..]).to_le_bytes(),
        source[7..11]
    );
    let mut wanted = source.to_vec();
    wanted[11..13].copy_from_slice(&actual[11..13]);
    let crc = dof100_wire::checksum(&wanted[11..]);
    wanted[7..11].copy_from_slice(&crc.to_le_bytes());
    actual == wanted
}
fn wallet(snapshot: &Value, source: &Value) -> Value {
    let g = globals(snapshot);
    let owner = source["Owner"].as_str().unwrap();
    let foreign = source["ForeignOwner"].as_str().unwrap();
    let mirrors = ["Id", "Sibling", "Foreign", "Other"]
        .into_iter()
        .map(|name| {
            role(snapshot, source[name].as_u64().unwrap() as u16)
                .state()
                .unwrap()["cera"]
                .clone()
        })
        .collect::<Vec<_>>();
    json!({"Owner":g["AccountCera"][owner],"Foreign":g["AccountCera"][foreign],"Mirrors":mirrors})
}
const ASSET_FIELDS: [&str; 13] = [
    "inventory",
    "gold",
    "cera",
    "avatar_inventory",
    "pet_inventory",
    "adventure_item_expiry",
    "equipment",
    "equipment_craft",
    "unsealed",
    "durability",
    "change_ability",
    "inventory_locks",
    "skill_switch_cn",
];
fn same_assets(actual: &Value, expected: &Value) -> bool {
    expected["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .all(|raw| {
            let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
            let native = role(actual, row.id);
            let a = native.state().unwrap();
            let b = row.state().unwrap();
            row.account_id == native.account_id
                && ASSET_FIELDS
                    .into_iter()
                    .all(|field| a.get(field) == b.get(field))
        })
}
fn role_changes(before: &Value, after: &Value, id: u16) -> std::collections::BTreeSet<String> {
    let old = role(before, id).state().unwrap();
    let new = role(after, id).state().unwrap();
    old.as_object()
        .unwrap()
        .keys()
        .chain(new.as_object().unwrap().keys())
        .filter(|key| old.get(*key) != new.get(*key))
        .cloned()
        .collect()
}
fn replay_aba(sql: &mut Conn, op: &Value) {
    let before = snapshot(sql);
    let owner = op["Owner"].as_str().unwrap();
    let source_old = globals(&op["Before"]);
    let source_new = globals(&op["After"]);
    let mut native = globals(&before);
    assert_eq!(
        native["AccountFixedMaterials"][owner],
        source_old["AccountFixedMaterials"][owner]
    );
    assert_eq!(
        source_old["AccountFixedMaterials"][owner]["Counts"],
        source_new["AccountFixedMaterials"][owner]["Counts"]
    );
    let revision = source_old["AccountFixedMaterials"][owner]["Revision"]
        .as_i64()
        .unwrap();
    assert_eq!(
        source_new["AccountFixedMaterials"][owner]["Revision"],
        revision + 2
    );
    let mut expected = source_old.clone();
    expected["AccountFixedMaterials"][owner]["Revision"] = json!(revision + 2);
    assert_eq!(expected, source_new);
    assert_eq!(op["Before"]["Characters"], op["After"]["Characters"]);
    assert_eq!(op["Before"]["Accounts"], op["After"]["Accounts"]);
    assert_eq!(op["Before"]["Documents"], op["After"]["Documents"]);
    native["AccountFixedMaterials"][owner]["Revision"] = json!(revision + 2);
    sql.query_drop("START TRANSACTION").unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params! {"rev"=>before["Revision"].as_i64().unwrap()+2,"globals"=>native.to_string()},
    )
    .unwrap();
    sql.query_drop("COMMIT").unwrap();
    let after = snapshot(sql);
    assert_eq!(after["Characters"], before["Characters"]);
    assert_eq!(after["Accounts"], before["Accounts"]);
    assert_eq!(after["Documents"], before["Documents"]);
}
fn save_observed(source: &str, obs: &[Value]) {
    std::fs::write(
        std::path::Path::new(source).with_file_name("native-observed.json"),
        serde_json::to_vec_pretty(obs).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Actual source C510 package wallet and token through real source/native HTTP/TCP and isolated SQL only"]
fn actual_csharp_package_wallet_through_native_tcp() {
    let source_path = std::env::var("CSHARP_PACKAGE_WALLET_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_PACKAGE_WALLET_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_package_wallet_rust_")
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
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 6);
    let mut differences = Vec::new();
    let mut observed = Vec::new();
    let mut commands = 0;
    for case in cases {
        sql.query_drop("DELETE FROM cn100_documents").unwrap();
        sql.query_drop("DELETE FROM cn100_characters").unwrap();
        sql.query_drop("DELETE FROM cn100_accounts").unwrap();
        seed(&mut sql, &case["Initial"]);
        let ops = case["Operations"].as_array().unwrap();
        let clock = Arc::new(Clock(AtomicU64::new(ops[0]["Now"].as_u64().unwrap())));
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
        for op in ops {
            clock.0.store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let label = op["Peer"].as_str().unwrap();
            match op["Kind"].as_str().unwrap() {
                "connect" => {
                    next_peer += 1;
                    assert!(
                        peers
                            .insert(label.to_owned(), Peer::connect(address, next_peer))
                            .is_none()
                    );
                }
                "bind" => {
                    http_login(auth_address, &decode(&op["LoginBody"]));
                    peers
                        .get_mut(label)
                        .unwrap()
                        .request(585, &decode(&op["Body"]));
                }
                "prelude" => {
                    let opcode = op["Opcode"].as_u64().unwrap() as u16;
                    let frames = peers
                        .get_mut(label)
                        .unwrap()
                        .exchange(opcode, &decode(&op["Body"]));
                    if opcode == 1 {
                        assert!(frames.iter().any(|f| key(f) == (1, 1) && f[16] == 1));
                    }
                }
                "external" => {
                    let _gate = game.test_services.command_gate.lock().unwrap();
                    replay_aba(&mut sql, op);
                }
                "select" | "package" => {
                    let before = snapshot(&mut sql);
                    let peer = peers.get_mut(label).unwrap();
                    let opcode = op["Opcode"].as_u64().unwrap() as u16;
                    let id = op["Selected"].as_u64().unwrap() as u16;
                    if opcode == 510 {
                        assert_eq!(
                            game.test_services.online.lock().unwrap().get(&id),
                            Some(&peer.number)
                        );
                    }
                    if op["Fault"] == true {
                        sql.query_drop("CREATE TRIGGER package_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C510 wallet CAS failure'").unwrap();
                    }
                    let exchange = if opcode == 510 {
                        peer.exchange_observed(opcode, &decode(&op["Body"]))
                    } else {
                        Ok(peer.exchange(opcode, &decode(&op["Body"])))
                    };
                    if op["Fault"] == true {
                        sql.query_drop("DROP TRIGGER package_wallet_fault").unwrap();
                    }
                    let after = snapshot(&mut sql);
                    let frames = match exchange {
                        Ok(frames) => frames,
                        Err(error) => {
                            commands += 1;
                            println!(
                                "NATIVE_PACKAGE_WALLET_TRANSPORT_DIFF case={} op={} error={error}",
                                case["Name"], op["Name"]
                            );
                            differences.push(json!({"Case":case["Name"],"Operation":op["Name"],"TransportError":error.to_string()}));
                            observed.push(json!({"Case":case["Name"],"Operation":op["Name"],"TransportError":error.to_string(),"NativeBefore":before,"NativeAfter":after}));
                            save_observed(&source_path, &observed);
                            break;
                        }
                    };
                    let frames = if opcode == 4 {
                        assert!(frames.iter().any(|f| key(f) == (1, 4) && f[16] == 1));
                        assert_eq!(
                            game.test_services.online.lock().unwrap().get(&id),
                            Some(&peer.number)
                        );
                        frames
                            .into_iter()
                            .filter(|f| key(f) == (0, 53))
                            .collect::<Vec<_>>()
                    } else {
                        commands += 1;
                        frames
                    };
                    let wanted = op["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode)
                        .collect::<Vec<_>>();
                    let frames_equal = frames.len() == wanted.len()
                        && frames.iter().zip(&wanted).all(|(a, b)| frame_eq(a, b));
                    let before_wallet = wallet(&before, &source) == wallet(&op["Before"], &source);
                    let after_wallet = wallet(&after, &source) == wallet(&op["After"], &source);
                    let before_assets = same_assets(&before, &op["Before"]);
                    let after_assets = same_assets(&after, &op["After"]);
                    let rev_delta = after["Revision"].as_i64().unwrap()
                        - before["Revision"].as_i64().unwrap()
                        == op["After"]["Revision"].as_i64().unwrap()
                            - op["Before"]["Revision"].as_i64().unwrap();
                    let fixed = globals(&after)["AccountFixedMaterials"]
                        == globals(&op["After"])["AccountFixedMaterials"]
                        && globals(&before)["AccountFixedMaterials"]
                            == globals(&op["Before"])["AccountFixedMaterials"];
                    let no_other = before["Accounts"] == after["Accounts"]
                        && before["Documents"] == after["Documents"];
                    let changed = if opcode == 510 {
                        let id = op["Selected"].as_u64().unwrap() as u16;
                        role_changes(&before, &after, id)
                            == role_changes(&op["Before"], &op["After"], id)
                    } else {
                        true
                    };
                    let selected_cera = opcode != 4
                        || role(&after, id).state().unwrap()["cera"] == op["SelectedCera"];
                    let compare = json!({"Frames":frames_equal,"C4SelectedCera":selected_cera,"BeforeWallet":before_wallet,"AfterWallet":after_wallet,"BeforeAssets":before_assets,"AfterAssets":after_assets,"WorldDelta":rev_delta,"Fixed":fixed,"AccountsDocuments":no_other,"ChangedKeys":changed});
                    let name = if opcode == 4 {
                        "select".to_owned()
                    } else {
                        op["Name"].as_str().unwrap().to_owned()
                    };
                    let actual = json!({"Case":case["Name"],"Operation":name,"Peer":label,"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Compare":compare});
                    println!(
                        "NATIVE_PACKAGE_WALLET_OBSERVED case={} op={} compare={} wallet_actual={} wallet_source={}",
                        case["Name"],
                        name,
                        compare,
                        wallet(&after, &source),
                        wallet(&op["After"], &source)
                    );
                    if compare.as_object().unwrap().values().any(|v| v != true) {
                        differences
                            .push(json!({"Case":case["Name"],"Operation":name,"Compare":compare}));
                    }
                    observed.push(actual);
                    save_observed(&source_path, &observed);
                }
                _ => panic!("unknown source operation"),
            }
        }
        drop(peers);
        game.stop();
        auth.stop();
    }
    println!(
        "NATIVE_PACKAGE_WALLET_SUMMARY cases={} commands={commands} mismatches={}",
        cases.len(),
        differences.len()
    );
    assert!(
        differences.is_empty(),
        "strict C510 original physical/packet differences: {differences:?}"
    );
    println!(
        "NATIVE_PACKAGE_WALLET_CSHARP_PASS cases={} commands={commands}",
        cases.len()
    );
}
