// Observed original C306 material/legacy Cera wallet parity probe. This test-only module uses the existing real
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
    fn request(&mut self, op: u16, body: &[u8]) -> io::Result<()> {
        let mut packet = vec![0; 13];
        packet[0] = 1;
        packet[1..3].copy_from_slice(&op.to_le_bytes());
        packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
        packet[11..13].copy_from_slice(&self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let check = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&check.to_le_bytes());
        self.stream.write_all(&packet)
    }
    fn exchange_observed(&mut self, op: u16, body: &[u8]) -> (Vec<Vec<u8>>, Option<String>) {
        self.stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let mut frames = Vec::new();
        if let Err(e) = self.request(op, body).and_then(|_| self.request(637, &[])) {
            return (frames, Some(e.to_string()));
        }
        for _ in 0..512 {
            match self.frame() {
                Ok(frame) if key(&frame) == (1, 637) => return (frames, None),
                Ok(frame) => frames.push(frame),
                Err(error) => return (frames, Some(error.to_string())),
            }
        }
        (
            frames,
            Some(format!("actual C637 barrier missing after C{op}")),
        )
    }
    fn exchange(&mut self, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        let (frames, error) = self.exchange_observed(op, body);
        assert!(error.is_none(), "actual route failed C{op}: {error:?}");
        frames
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
fn wallets(snapshot: &Value, source: &Value) -> Value {
    let g = globals(snapshot);
    let owner = source["Owner"].as_str().unwrap();
    let other_owner = source["ForeignOwner"].as_str().unwrap();
    let ids = [
        source["Role"].as_u64().unwrap() as u16,
        source["Sibling"].as_u64().unwrap() as u16,
        source["Foreign"].as_u64().unwrap() as u16,
        source["Other"].as_u64().unwrap() as u16,
    ];
    let mirrors = ids.map(|id| {
        role(snapshot, id)
            .state()
            .unwrap()
            .get("cera")
            .and_then(Value::as_i64)
            .unwrap_or(0)
    });
    json!({"Owner":g["AccountCera"].get(owner),"Foreign":g["AccountCera"].get(other_owner),"Mirrors":mirrors})
}
fn assets(snapshot: &Value, source: &Value) -> Value {
    let g = globals(snapshot);
    let owner = source["Owner"].as_str().unwrap();
    let foreign = source["ForeignOwner"].as_str().unwrap();
    json!({"Capacity":g["AccountCargoCapacity"][owner],"Pool":g["AccountFixedMaterials"][owner],"ForeignPool":g["AccountFixedMaterials"][foreign],"Block":g["AccountFixedMaterialBlocks"].get(owner)})
}
fn selected(frames: &[Vec<u8>]) -> bool {
    frames.iter().any(|f| key(f) == (1, 4) && f[16] == 1)
}
fn success(frames: &[Vec<u8>], opcode: u16) -> bool {
    frames.iter().any(|f| key(f) == (1, opcode) && f[16] == 1)
}
fn source_frames(values: &Value) -> Vec<Vec<u8>> {
    values.as_array().unwrap().iter().map(decode).collect()
}
fn wire_equal(actual: &[Vec<u8>], source: &[Vec<u8>]) -> bool {
    if actual.len() != source.len() {
        return false;
    }
    actual.iter().zip(source).all(|(a, b)| {
        if a[15] == 1 || b[15] == 1 {
            return a == b;
        }
        let mut b = b.clone();
        b[11..13].copy_from_slice(&a[11..13]);
        let crc = dof100_wire::checksum(&b[11..]);
        b[7..11].copy_from_slice(&crc.to_le_bytes());
        *a == b
    })
}
fn scoped(frames: &[Vec<u8>]) -> Vec<Vec<u8>> {
    frames
        .iter()
        .filter(|f| key(f) == (0, 53) || key(f) == (0, 13) && f.get(16) == Some(&12))
        .cloned()
        .collect()
}
fn role_assets(snapshot: &Value, source: &Value) -> Value {
    let ids = [
        source["Role"].as_u64().unwrap() as u16,
        source["Sibling"].as_u64().unwrap() as u16,
        source["Foreign"].as_u64().unwrap() as u16,
        source["Other"].as_u64().unwrap() as u16,
    ];
    json!(ids.map(|id| {
        let state = role(snapshot, id).state().unwrap();
        let mut asset = serde_json::Map::new();
        for field in [
            "gold",
            "cera",
            "inventory",
            "equipment",
            "equipment_lock",
            "inventory_locks",
            "sort_lock",
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
            "mail_receipts",
            "skill_switch_cn",
        ] {
            if let Some(value) = state.get(field) {
                asset.insert(field.to_owned(), value.clone());
            }
        }
        asset
    }))
}
fn audit_spend(before: &Value, after: &Value, source: &Value, frames: &[Vec<u8>], case: &Value) {
    let old = assets(before, source);
    let new = assets(after, source);
    let opcode = case["Opcode"].as_u64().unwrap() as u16;
    let material = case["MaterialCost"].as_i64().unwrap();
    let gold = case["GoldCost"].as_i64().unwrap();
    if success(frames, opcode) {
        assert_eq!(
            new["Capacity"], case["TargetCapacity"],
            "only original target capacity {}",
            case["Name"]
        );
        assert_eq!(
            new["Pool"]["Counts"][4].as_i64().unwrap(),
            old["Pool"]["Counts"][4].as_i64().unwrap() - material,
            "exact original material fee"
        );
        assert_eq!(
            new["Pool"]["Revision"].as_i64().unwrap(),
            old["Pool"]["Revision"].as_i64().unwrap() + if material > 0 { 1 } else { 0 },
            "original fixed pool revision"
        );
        assert_eq!(new["ForeignPool"], old["ForeignPool"]);
        assert_eq!(new["Block"], old["Block"]);
        for i in 0..12 {
            if i != 4 {
                assert_eq!(new["Pool"]["Counts"][i], old["Pool"]["Counts"][i]);
            }
        }
        let id = source["Role"].as_u64().unwrap() as u16;
        for raw in after["Characters"].as_array().unwrap() {
            let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
            let state = row.state().unwrap();
            let prior = role(before, row.id).state().unwrap();
            let prior_gold = prior["gold"].as_i64().unwrap_or(0);
            let next_gold = state["gold"].as_i64().unwrap_or(0);
            assert_eq!(
                next_gold,
                prior_gold - if row.id == id { gold } else { 0 },
                "only selected role gold fee"
            );
            assert!(
                !state["inventory"].as_array().is_some_and(|v| v
                    .iter()
                    .any(|x| x[0].as_i64().is_some_and(|n| (363..=374).contains(&n)))),
                "never duplicate fixed rows"
            );
        }
        assert_eq!(before["Accounts"], after["Accounts"]);
        assert_eq!(before["Documents"], after["Documents"]);
        assert_eq!(
            after["Revision"].as_i64().unwrap(),
            before["Revision"].as_i64().unwrap() + 1,
            "wallet/capacity/material one original world CAS"
        );
    } else {
        assert_eq!(
            before, after,
            "rejected capacity is physically inert {}",
            case["Name"]
        );
    }
}
fn fault_on(sql: &mut Conn) {
    sql.query_drop("UPDATE capacity_wallet_probe SET n=0")
        .unwrap();
    sql.query_drop("CREATE TRIGGER capacity_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE capacity_wallet_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='capacity wallet actual SQL failure'; END").unwrap();
}
fn fault_off(sql: &mut Conn) -> i64 {
    sql.query_drop("DROP TRIGGER capacity_wallet_fault")
        .unwrap();
    sql.query_first("SELECT n FROM capacity_wallet_probe")
        .unwrap()
        .unwrap()
}
fn save_observed(source: &str, value: &[Value]) {
    std::fs::write(
        std::path::Path::new(source).with_file_name("native-observed.json"),
        serde_json::to_vec_pretty(value).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Observed source real material C306 / warm historical Cera migration; GitHub Actions only"]
fn actual_csharp_capacity_wallet_cas() {
    let source_path = std::env::var("CSHARP_CAPACITY_WALLET_CAS_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&source_path).unwrap()).unwrap();
    let db = std::env::var("RUST_CAPACITY_WALLET_CAS_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_capacity_wallet_cas_rust_")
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
    sql.query_drop("CREATE TABLE capacity_wallet_probe(n BIGINT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    sql.query_drop("INSERT INTO capacity_wallet_probe VALUES(0)")
        .unwrap();
    let mut observed = Vec::new();
    let mut exact = 0;
    let mut controls = 0;
    let mut blocked = 0;
    for case in source["Cases"].as_array().unwrap() {
        sql.query_drop("DELETE FROM cn100_documents").unwrap();
        sql.query_drop("DELETE FROM cn100_characters").unwrap();
        sql.query_drop("DELETE FROM cn100_accounts").unwrap();
        seed(&mut sql, &case["Initial"]);
        let clock = Arc::new(Clock(AtomicU64::new(case["Now"].as_u64().unwrap() * 1000)));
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
        let owner = source["Owner"].as_str().unwrap();
        let login = serde_json::to_vec(
            &json!({"account":owner,"password":"capacity-wallet-only","mac":"aabbccddee10"}),
        )
        .unwrap();
        http_login(auth_address, &login);
        let mut peer = Peer::connect(address, 1);
        let _ = peer.exchange(585, &[vec![0; 8], b"aabbccddee10".to_vec()].concat());
        let _ = peer.exchange(8, &[]);
        let (select, select_error) = peer.exchange_observed(4, &[0, 0]);
        let active = select_error.is_none();
        let selected_id = source["Role"].as_u64().unwrap() as u16;
        if active && selected(&select) {
            assert_eq!(
                game.test_services.online.lock().unwrap().get(&selected_id),
                Some(&peer.number),
                "actual current owner after C4"
            );
        }
        if !active {
            let _gate = game.test_services.command_gate.lock().unwrap();
        }
        let before = snapshot(&mut sql);
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let first_fault = case["Fault"].as_bool().unwrap();
        if active && first_fault {
            fault_on(&mut sql);
        }
        let first = if active {
            peer.exchange(opcode, &[])
        } else {
            Vec::new()
        };
        let attempts = if active && first_fault {
            fault_off(&mut sql)
        } else {
            -1
        };
        let after_first = snapshot(&mut sql);
        audit_spend(&before, &after_first, &source, &first, case);
        let mut after = after_first.clone();
        let mut retry = Vec::new();
        if active && !case["RetryFrames"].as_array().unwrap().is_empty() {
            retry = peer.exchange(opcode, &[]);
            after = snapshot(&mut sql);
            audit_spend(&after_first, &after, &source, &retry, case);
        }
        let mut repeat = Vec::new();
        let mut after_repeat = after.clone();
        if active && !case["RepeatFrames"].as_array().unwrap().is_empty() {
            repeat = peer.exchange(opcode, &[]);
            after_repeat = snapshot(&mut sql);
            if success(&first, opcode) || success(&retry, opcode) {
                assert!(
                    !success(&repeat, opcode),
                    "no repeat capacity beyond material limit"
                );
            }
            audit_spend(&after, &after_repeat, &source, &repeat, case);
        }
        if active {
            let _ = peer.exchange(7, &[]);
        } else {
            drop(peer);
            let id = source["Role"].as_u64().unwrap() as u16;
            let until = std::time::Instant::now() + Duration::from_secs(5);
            while game.test_services.online.lock().unwrap().contains_key(&id)
                && std::time::Instant::now() < until
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            let login = serde_json::to_vec(
                &json!({"account":owner,"password":"capacity-wallet-only","mac":"aabbccddee11"}),
            )
            .unwrap();
            http_login(auth_address, &login);
            peer = Peer::connect(address, 2);
            let _ = peer.exchange(585, &[vec![0; 8], b"aabbccddee11".to_vec()].concat());
        }
        let _ = peer.exchange(8, &[]);
        let (sibling, sibling_error) = peer.exchange_observed(4, &[1, 0]);
        if sibling_error.is_none() && selected(&sibling) {
            let sibling_id = source["Sibling"].as_u64().unwrap() as u16;
            assert_eq!(
                game.test_services.online.lock().unwrap().get(&sibling_id),
                Some(&peer.number),
                "actual sibling owner"
            );
        }
        let final_state = snapshot(&mut sql);
        let compare = json!({
            "Selected":selected(&select)&&select_error.is_none(),
            "C4Wallet":wallets(&before,&source)==wallets(&case["Selected"],&source),
            "C4Physical":role_assets(&before,&source)==role_assets(&case["Selected"],&source),
            "FirstWallet":wallets(&after_first,&source)==wallets(&case["AfterFirst"],&source),
            "FirstPhysical":role_assets(&after_first,&source)==role_assets(&case["AfterFirst"],&source),
            "C4Display":wire_equal(&scoped(&select),&scoped(&source_frames(&case["SelectFrames"]))),
            "First":wire_equal(&first,&source_frames(&case["Frames"])),
            "Attempts":attempts==case["Attempts"].as_i64().unwrap(),
            "Retry":wire_equal(&retry,&source_frames(&case["RetryFrames"])),
            "Repeat":wire_equal(&repeat,&source_frames(&case["RepeatFrames"])),
            "WalletAfter":wallets(&after,&source)==wallets(&case["After"],&source),
            "PhysicalAfter":role_assets(&after,&source)==role_assets(&case["After"],&source),
            "RepeatPhysical":role_assets(&after_repeat,&source)==role_assets(&case["AfterRepeat"],&source),
            "WorldDelta":after["Revision"].as_i64().unwrap()-before["Revision"].as_i64().unwrap()==case["After"]["Revision"].as_i64().unwrap()-case["Selected"]["Revision"].as_i64().unwrap(),
            "MaterialAfter":assets(&after,&source)==assets(&case["After"],&source),
            "Sibling":selected(&sibling)&&sibling_error.is_none()&&wire_equal(&scoped(&sibling),&scoped(&source_frames(&case["SiblingFrames"]))),
            "FinalWallet":wallets(&final_state,&source)==wallets(&case["Final"],&source),
            "FinalPhysical":role_assets(&final_state,&source)==role_assets(&case["Final"],&source)
        });
        let equal = compare.as_object().unwrap().values().all(|v| v == true);
        let name = case["Name"].as_str().unwrap();
        if name.starts_with("canonical") || name == "insufficient-material-no-write" {
            controls += 1;
        }
        if case["Blocked"] == true {
            assert!(!success(&first, opcode) && !success(&retry, opcode));
            assert_eq!(assets(&before, &source), assets(&after, &source));
            assert_eq!(wallets(&before, &source), wallets(&after, &source));
            assert!(
                !selected(&select),
                "conflicting original fixed authority remains protective refusal"
            );
            blocked += 1;
        } else {
            assert!(
                equal,
                "legal source capacity must match physical wallets, assets and actual frames {name}: {compare}"
            );
            exact += 1;
        }
        observed.push(json!({"Case":name,"Compare":compare,"NativeSelected":before,"NativeAfterFirst":after_first,"NativeAfter":after,"NativeAfterRepeat":after_repeat,"NativeFinal":final_state,"NativeFrames":first.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"NativeRetry":retry.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"NativeRepeat":repeat.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"NativeC4":select.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"NativeSibling":sibling.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"NativeAttempts":attempts,"SelectError":select_error,"SiblingError":sibling_error,"C306Exercised":active,"Source":case}));
        save_observed(&source_path, &observed);
        println!(
            "NATIVE_CAPACITY_WALLET_CAS_CASE name={name} compare={compare} native_c4_wallet={} native_after_wallet={} source_after_wallet={}",
            wallets(&before, &source),
            wallets(&after, &source),
            wallets(&case["After"], &source)
        );
        drop(peer);
        game.stop();
        auth.stop();
    }
    assert_eq!(observed.len(), 13);
    assert_eq!(controls, 3);
    assert_eq!(blocked, 1);
    assert_eq!(exact, 12);
    println!(
        "NATIVE_CAPACITY_WALLET_CAS_CSHARP_PASS cases={} controls={controls} exact={exact} protected={blocked} actual_http_tcp=true blocked_parity=false",
        observed.len()
    );
}
