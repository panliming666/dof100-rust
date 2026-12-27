// Original twelve-slot shared fixed material projection and hidden-version rejection through real TCP and SQL.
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
use dof100_domain::native_shared_materials::SharedMaterialKind;
const ASSET_FIELDS: [&str; 11] = [
    "inventory",
    "adventure_item_expiry",
    "gold",
    "cera",
    "personal_cargo_items",
    "inventory_locks",
    "unsealed",
    "durability",
    "equipment_craft",
    "change_ability",
    "fixed_fixture_unrelated",
];
fn pool<'a>(g: &'a Value, owner: &str) -> &'a Value {
    &g["AccountFixedMaterials"][owner]
}
fn no_physical_fixed(snapshot: &Value) {
    for raw in snapshot["Characters"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        let state = row.state().unwrap();
        for r in state["inventory"].as_array().unwrap() {
            let slot = r[0].as_u64().unwrap() as u16;
            let item = r[1].as_u64().unwrap() as u32;
            assert!(
                SharedMaterialKind::from_slot(slot).is_none()
                    && SharedMaterialKind::from_item(item).is_none(),
                "no duplicated physical fixed row on {}",
                row.id
            );
        }
    }
}
fn wire_fixed(frame: &[u8], physical: &Value, owner: &str) {
    assert_eq!(key(frame), (0, 13));
    assert_eq!(frame[16], 0);
    let count = u16::from_le_bytes(frame[19..21].try_into().unwrap()) as usize;
    assert_eq!(frame.len(), 21 + 153 * count);
    let mut fixed = BTreeMap::new();
    for row in frame[21..].chunks_exact(153) {
        let slot = u16::from_le_bytes(row[..2].try_into().unwrap());
        let item = u32::from_le_bytes(row[2..6].try_into().unwrap());
        let n = u32::from_le_bytes(row[6..10].try_into().unwrap());
        if SharedMaterialKind::from_slot(slot).is_some() {
            assert!(fixed.insert(slot, (item, n)).is_none());
        } else {
            assert!(SharedMaterialKind::from_item(item).is_none());
        }
        assert_ne!(
            (slot, item),
            (67, 10302653),
            "expired voucher filtered on wire not physically rewritten"
        );
    }
    let g = globals(physical);
    let counts = pool(&g, owner)["Counts"].as_array().unwrap();
    for (i, kind) in SharedMaterialKind::ALL.into_iter().enumerate() {
        let count = counts[i].as_u64().unwrap() as u32;
        if count == 0 {
            assert!(!fixed.contains_key(&kind.slot()));
        } else {
            assert_eq!(fixed.get(&kind.slot()), Some(&(kind.item(), count)));
        }
    }
}
fn assert_source_assets(physical: &Value, source: &Value) {
    let g = globals(physical);
    let sg = globals(source);
    for field in [
        "AccountFixedMaterials",
        "AccountCera",
        "AccountCargoItems",
        "AccountCargoCapacity",
    ] {
        assert_eq!(
            g.get(field),
            sg.get(field),
            "source actual fixed view global {field}"
        );
    }
    for raw in source["Characters"].as_array().unwrap() {
        let src: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        let row = role(physical, src.id);
        assert_eq!(row.account_id, src.account_id);
        let a = row.state().unwrap();
        let b = src.state().unwrap();
        for field in ASSET_FIELDS {
            assert_eq!(
                a.get(field),
                b.get(field),
                "source exact physical role {} {field}",
                row.id
            );
        }
        if src.state_json.contains(r"\u0069nventory") {
            assert!(
                row.state_json.contains(r"\u0069nventory"),
                "old JSON lexical key must stay raw"
            );
        }
    }
    no_physical_fixed(physical);
    no_physical_fixed(source);
}
fn replay_aba(sql: &mut Conn, op: &Value) {
    let before = snapshot(sql);
    let owner = op["Owner"].as_str().unwrap();
    let source_old = globals(&op["Before"]);
    let source_new = globals(&op["After"]);
    let g = globals(&before);
    assert_eq!(pool(&g, owner), pool(&source_old, owner));
    assert_eq!(
        pool(&source_old, owner)["Counts"],
        pool(&source_new, owner)["Counts"]
    );
    let revision = pool(&source_old, owner)["Revision"].as_i64().unwrap();
    assert_eq!(pool(&source_new, owner)["Revision"], revision + 2);
    let mut wanted = source_old.clone();
    wanted["AccountFixedMaterials"][owner]["Revision"] = json!(revision + 2);
    assert_eq!(
        wanted, source_new,
        "actual source changed only owner fixed token"
    );
    // Source's actual shared material writer canonicalized a single old
    // inventory property spelling in an uninvolved same-owner archived role.
    // The selected and actual external payer both remain byte-identical.
    // Import exactly this observed source raw delta in the isolated fixture,
    // CAS checking the same original row. No asset/semantic change is allowed.
    let external = op["External"].as_u64().unwrap() as u16;
    let selected = op["Selected"].as_u64().unwrap() as u16;
    let lexical = op["Lexical"].as_u64().unwrap() as u16;
    assert_ne!(external, selected);
    assert_ne!(external, lexical);
    assert_ne!(selected, lexical);
    let records = |snapshot: &Value| {
        snapshot["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                (
                    serde_json::from_str::<CharacterRecord>(v.as_str().unwrap())
                        .unwrap()
                        .id,
                    v.as_str().unwrap().to_owned(),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    let old_records = records(&op["Before"]);
    let new_records = records(&op["After"]);
    let native_records = records(&before);
    assert_eq!(old_records.len(), new_records.len());
    for (id, raw) in &old_records {
        if *id != lexical {
            assert_eq!(
                new_records.get(id),
                Some(raw),
                "source other role raw unchanged"
            );
        }
    }
    let old_lexical: CharacterRecord = serde_json::from_str(&old_records[&lexical]).unwrap();
    let new_lexical: CharacterRecord = serde_json::from_str(&new_records[&lexical]).unwrap();
    assert_eq!(old_lexical.account_id, owner);
    assert_eq!(new_lexical.account_id, owner);
    assert_eq!(old_lexical.state().unwrap(), new_lexical.state().unwrap());
    let mut expected_lexical = old_lexical.clone();
    assert!(expected_lexical.state_json.contains(r#""\u0069nventory""#));
    expected_lexical.state_json = expected_lexical
        .state_json
        .replace(r#""\u0069nventory""#, "\"inventory\"");
    assert_eq!(expected_lexical, new_lexical);
    assert_eq!(
        native_records[&lexical], old_records[&lexical],
        "exact physical old lexical source row CAS prior"
    );
    assert_eq!(op["Before"]["Accounts"], op["After"]["Accounts"]);
    assert_eq!(op["Before"]["Documents"], op["After"]["Documents"]);
    assert_eq!(
        op["After"]["Revision"].as_i64().unwrap() - op["Before"]["Revision"].as_i64().unwrap(),
        2
    );
    let mut updated = g;
    updated["AccountFixedMaterials"][owner]["Revision"] = json!(revision + 2);
    sql.query_drop("START TRANSACTION").unwrap();
    if old_records[&lexical] != new_records[&lexical] {
        sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND snapshot_json=:old",params!{"next"=>&new_records[&lexical],"id"=>lexical,"owner"=>owner,"old"=>&old_records[&lexical]}).unwrap();
        assert_eq!(
            sql.affected_rows(),
            1,
            "apply only source observed external raw reserialization"
        );
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params! {"rev"=>before["Revision"].as_i64().unwrap()+2,"globals"=>updated.to_string()},
    )
    .unwrap();
    sql.query_drop("COMMIT").unwrap();
    let after = snapshot(sql);
    let mut expected_records = native_records;
    expected_records.insert(lexical, new_records[&lexical].clone());
    assert_eq!(records(&after), expected_records);
    assert_eq!(after["Accounts"], before["Accounts"]);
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
#[ignore = "Actual source C4 shared fixed host and C19 hidden revision real HTTP/TCP/MySQL Actions only"]
fn actual_csharp_fixed_host_through_native_tcp() {
    let source_path = std::env::var("CSHARP_FIXED_HOST_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_FIXED_HOST_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_fixed_host_rust_")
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
    assert_eq!(
        source["FixedIds"],
        json!(
            SharedMaterialKind::ALL
                .into_iter()
                .map(|k| k.item())
                .collect::<Vec<_>>()
        )
    );
    let producers = source["Producers"].as_array().unwrap();
    assert_eq!(producers.len(), 50);
    for grant in producers {
        let owner = grant["Owner"].as_str().unwrap();
        let kind = SharedMaterialKind::from_item(grant["Item"].as_u64().unwrap() as u32).unwrap();
        let before = globals(&grant["Before"]);
        let after = globals(&grant["After"]);
        let mut expected = pool(&before, owner).clone();
        let index = usize::from(kind.slot() - 363);
        let old = expected["Counts"][index].as_i64().unwrap();
        let amount = grant["Amount"].as_i64().unwrap();
        expected["Counts"][index] = json!(
            old + if grant["Remove"] == true {
                -amount
            } else {
                amount
            }
        );
        expected["Revision"] = json!(expected["Revision"].as_i64().unwrap() + 1);
        assert_eq!(&expected, pool(&after, owner));
        assert_eq!(
            grant["After"]["Revision"].as_i64().unwrap()
                - grant["Before"]["Revision"].as_i64().unwrap(),
            1
        );
        no_physical_fixed(&grant["Before"]);
        no_physical_fixed(&grant["After"]);
    }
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
    let mut selects = 0;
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
            "select" => {
                let peer = peers.get_mut(name).unwrap();
                let before = snapshot(&mut sql);
                let frames = peer.exchange(4, &decode(&op["Body"]));
                let after = snapshot(&mut sql);
                assert!(frames.iter().any(|f| key(f) == (1, 4) && f[16] == 1));
                let visible = frames
                    .into_iter()
                    .filter(|f| key(f) == (0, 13) && f.len() > 16 && f[16] == 0)
                    .collect::<Vec<_>>();
                observed.push(json!({"Case":"actual-C4-fixed-view","Peer":name,"NativeBefore":before,"NativeAfter":after,"NativeFrames":visible.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>() }));
                save_observed(&source_path, &observed);
                assert_eq!(visible.len(), 1);
                let wanted = decode(&op["Frames"][0]);
                compare_frame(&visible[0], &wanted, op);
                let owner = op["Owner"].as_str().unwrap();
                wire_fixed(&visible[0], &after, owner);
                assert_eq!(
                    before["Characters"], after["Characters"],
                    "fixed view never rewrites physical role storage"
                );
                assert_eq!(
                    globals(&before)["AccountFixedMaterials"],
                    globals(&after)["AccountFixedMaterials"]
                );
                assert_source_assets(&before, &op["Before"]);
                assert_source_assets(&after, &op["After"]);
                let snap = store.account_snapshot(owner).unwrap();
                assert_eq!(
                    crate::selection_session::fixed_view_revision(&snap, owner).unwrap(),
                    op["FixedRevision"].as_i64()
                );
                let id = op["Selected"].as_u64().unwrap() as u16;
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                selects += 1;
                frames_total += visible.len();
            }
            "external-aba" => {
                let peer = peers.get(name).unwrap();
                let id = op["Selected"].as_u64().unwrap() as u16;
                let _gate = game.test_services.command_gate.lock().unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                replay_aba(&mut sql, op);
            }
            "move" => {
                let id = op["Selected"].as_u64().unwrap() as u16;
                let peer = peers.get_mut(name).unwrap();
                assert_eq!(
                    game.test_services.online.lock().unwrap().get(&id),
                    Some(&peer.number)
                );
                let before = snapshot(&mut sql);
                let frames = peer.exchange(19, &decode(&op["Body"]));
                let after = snapshot(&mut sql);
                observed.push(json!({"Case":op["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>() }));
                save_observed(&source_path, &observed);
                let wanted = op["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                assert_eq!(frames.len(), wanted.len(), "source exact {}", op["Name"]);
                for (got, want) in frames.iter().zip(wanted) {
                    compare_frame(got, &want, &op["Name"]);
                }
                assert_source_assets(&before, &op["Before"]);
                assert_source_assets(&after, &op["After"]);
                if op["Allowed"] == false {
                    assert_eq!(before, after, "stale fixed token reject no write");
                } else {
                    assert_eq!(
                        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                        1
                    );
                    assert_eq!(before["Accounts"], after["Accounts"]);
                    assert_eq!(before["Documents"], after["Documents"]);
                    for raw in before["Characters"].as_array().unwrap() {
                        let row: CharacterRecord =
                            serde_json::from_str(raw.as_str().unwrap()).unwrap();
                        if row.id != id {
                            assert!(after["Characters"].as_array().unwrap().contains(raw));
                        }
                    }
                    assert_eq!(
                        globals(&before)["AccountFixedMaterials"],
                        globals(&after)["AccountFixedMaterials"]
                    );
                    wire_fixed(&frames[1], &after, "full");
                }
                cases += 1;
                frames_total += frames.len();
            }
            _ => panic!("unknown source operation"),
        }
    }
    assert_eq!(cases, source["Cases"].as_u64().unwrap() as usize);
    assert_eq!(cases, 2);
    assert_eq!(selects, source["Selects"].as_u64().unwrap() as usize);
    assert_eq!(selects, 10);
    drop(peers);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_FIXED_HOST_CSHARP_PASS cases={cases} selects={selects} frames={frames_total} producers=50 slots=12 actual_http_tcp=true"
    );
}
