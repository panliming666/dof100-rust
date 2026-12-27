// Original F127 warehouse rejected-deposit count resync through real source/native TCP and SQL.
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
fn assert_source_assets(physical: &Value, source: &Value) {
    let g = globals(physical);
    let sg = globals(source);
    for key in [
        "AccountFixedMaterials",
        "AccountCargoCapacity",
        "AccountCargoItems",
        "AccountCera",
    ] {
        assert_eq!(
            g.get(key),
            sg.get(key),
            "source original shared asset {key}"
        );
    }
    for raw in source["Characters"].as_array().unwrap() {
        let s: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        let r = role(physical, s.id);
        assert_eq!(s.account_id, r.account_id);
        let ss = s.state().unwrap();
        let state = r.state().unwrap();
        for key in [
            "inventory",
            "gold",
            "cera",
            "personal_cargo_items",
            "inventory_locks",
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
            "skill_switch_cn",
        ] {
            assert_eq!(
                state.get(key),
                ss.get(key),
                "same actual physical role {} {key}",
                r.id
            );
        }
    }
}
fn replay_external(sql: &mut Conn, op: &Value) {
    let id = op["Selected"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    let source_old = role(&op["Before"], id).state().unwrap();
    let source_new = role(&op["After"], id).state().unwrap();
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
    assert!(keys.contains("inventory"));
    for key in &keys {
        assert_eq!(
            state.get(key),
            source_old.get(key),
            "same real source external count change prior {key}"
        );
        if let Some(v) = source_new.get(key) {
            state[key.as_str()] = v.clone();
        } else {
            state.as_object_mut().unwrap().shift_remove(key);
        }
    }
    assert_eq!(op["Before"]["Accounts"], op["After"]["Accounts"]);
    assert_eq!(op["Before"]["Documents"], op["After"]["Documents"]);
    assert_eq!(op["Before"]["Globals"], op["After"]["Globals"]);
    assert_eq!(
        op["After"]["Revision"].as_i64().unwrap() - op["Before"]["Revision"].as_i64().unwrap(),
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
    let after = snapshot(sql);
    assert_eq!(after["Accounts"], before["Accounts"]);
    assert_eq!(after["Globals"], before["Globals"]);
    assert_eq!(after["Documents"], before["Documents"]);
    assert_source_assets(&after, &op["After"]);
}
fn save_observed(source: &str, obs: &[Value]) {
    std::fs::write(
        std::path::Path::new(source).with_file_name("native-observed.json"),
        serde_json::to_vec_pretty(obs).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Actual source F127 C19 rejection and real HTTP/TCP/MySQL Actions only"]
fn actual_csharp_cargo_resync_through_native_tcp() {
    let source_path = std::env::var("CSHARP_CARGO_RESYNC_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_CARGO_RESYNC_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_cargo_resync_rust_")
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
    // Test the read-only boundary before dispatch: current exact canonical
    // over-count is rejected, not a transfer authorization. Other quantities,
    // slots, templates and owners must not be promoted into this narrow path.
    let owner_snapshot = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let selected = owner_snapshot
        .characters
        .iter()
        .find(|r| r.id == source["Role"].as_u64().unwrap() as u16)
        .unwrap();
    let request = crate::personal_cargo::PersonalRequest {
        source: 0,
        source_slot: 367,
        destination: 2,
        target: 5,
        count: 99,
        item: 3037,
    };
    let now = source["Operations"][0]["Now"].as_u64().unwrap() as i64 / 1000;
    assert!(crate::personal_cargo::oversized_fixed_deposit(
        &owner_snapshot,
        selected,
        request,
        now
    ));
    for changed in [
        crate::personal_cargo::PersonalRequest {
            count: 10,
            ..request
        },
        crate::personal_cargo::PersonalRequest {
            count: 0,
            ..request
        },
        crate::personal_cargo::PersonalRequest {
            source_slot: 366,
            ..request
        },
        crate::personal_cargo::PersonalRequest {
            item: 3036,
            ..request
        },
        crate::personal_cargo::PersonalRequest {
            destination: 0,
            ..request
        },
    ] {
        assert!(!crate::personal_cargo::oversized_fixed_deposit(
            &owner_snapshot,
            selected,
            changed,
            now
        ));
    }
    let foreign = role(
        &source["Initial"],
        source["Foreign"].as_u64().unwrap() as u16,
    );
    assert!(!crate::personal_cargo::oversized_fixed_deposit(
        &owner_snapshot,
        &foreign,
        request,
        now
    ));
    assert_eq!(
        snapshot(&mut sql),
        source["Initial"],
        "fixed rejection guard never persists"
    );

    sql.query_drop("CREATE TABLE resync_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    sql.query_drop("INSERT INTO resync_write_probe VALUES(0)")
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
            "external" => {
                let _gate = game.test_services.command_gate.lock().unwrap();
                replay_external(&mut sql, op);
            }
            "resync" => {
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
                    sql.query_drop("UPDATE resync_write_probe SET n=0").unwrap();
                    sql.query_drop("CREATE TRIGGER resync_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE resync_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected native resync world write'; END").unwrap();
                }
                let frames = peer.exchange(19, &decode(&op["Body"]));
                if guard {
                    sql.query_drop("DROP TRIGGER resync_no_world_write")
                        .unwrap();
                    assert_eq!(
                        sql.query_first::<i64, _>("SELECT n FROM resync_write_probe")
                            .unwrap()
                            .unwrap(),
                        0
                    );
                }
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>() }));
                save_observed(&source_path, &observed);
                assert_eq!(before, after, "original resync physical zero writes");
                assert_source_assets(&before, &op["Before"]);
                assert_source_assets(&after, &op["After"]);
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(frames.len(), wanted.len(), "exact original {}", op["Name"]);
                for (got, want) in frames.iter().zip(wanted) {
                    compare_frame(got, &want, &op["Name"]);
                }
                cases += 1;
                frames_total += frames.len();
            }
            _ => panic!("unknown source operation"),
        }
    }
    assert_eq!(cases, source["Cases"].as_u64().unwrap() as usize);
    assert_eq!(cases, 39);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_CARGO_RESYNC_CSHARP_PASS cases={cases} frames={frames_total} actual_http_tcp=true"
    );
}
