use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Real native dispatcher barrier. The previous request and its
        // common post-dispatch have run before C637 can be accepted.
        self.send(637, &[]);
        self.until_barrier()
    }
    fn probe(&mut self) -> Vec<Vec<u8>> {
        self.send(637, &[]);
        self.until_barrier()
    }
    fn until_barrier(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native C637 barrier missing");
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn snapshot(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({
        "Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()
    })
}
fn seed(sql: &mut Conn, source: &Value) {
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let account: AccountRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{
            "id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let raw = raw.as_str().unwrap();
        let row: CharacterRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{
            "id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>raw
        }).unwrap();
    }
    for document in initial["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:raw)",params!{
            "key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"raw"=>document["Raw"].as_str().unwrap()
        }).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{
        "revision"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()
    }).unwrap();
    assert_eq!(snapshot(sql), *initial, "exact original physical seed");
}
fn compare_frame(actual: &[u8], source: &Value) {
    let mut expected = decode(source);
    // Every actual connection frame's sequence and checksum were checked
    // independently in Client::frame. The original session has its own
    // sequence; substitute that difference only, preserving all other bytes.
    if actual[15] == 1 {
        use flate2::read::ZlibDecoder;
        assert_eq!(expected[15], 1);
        let decompress = |f: &[u8]| {
            let mut output = Vec::new();
            ZlibDecoder::new(&f[16..]).read_to_end(&mut output).unwrap();
            output
        };
        assert_eq!(
            decompress(actual),
            decompress(&expected),
            "actual scoped inflated body"
        );
        assert_eq!(&actual[..3], &expected[..3]);
        return;
    }
    assert_eq!(actual[15], 0);
    assert_eq!(expected[15], 0);
    expected[11..13].copy_from_slice(&actual[11..13]);
    let checksum = dof100_wire::checksum(&expected[11..]);
    expected[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(actual, expected);
}

fn temporary(value: &str, prefix: &str, n: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == n
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn connect(
    address: SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    account: &str,
    password: &str,
    mac: &str,
    now: u64,
) -> Client {
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert_eq!(auth.login(&body, now).unwrap().status, 200);
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(client.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    client.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        client
            .exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(
        client
            .exchange(8, &[])
            .iter()
            .any(|f| f[0] == 0 && op(f) == 2)
    );
    client
}
fn scoped(frames: Vec<Vec<u8>>, setup: bool) -> Vec<Vec<u8>> {
    frames
        .into_iter()
        .filter(|f| f[0] == 1 && op(f) == 44 || !setup && f[0] == 0 && op(f) == 14)
        .collect()
}
fn compare_frames(got: &[Vec<u8>], expected: &Value) -> usize {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        got.len(),
        expected.len(),
        "actual source scoped frame count"
    );
    for (actual, expected) in got.iter().zip(expected) {
        compare_frame(actual, expected);
    }
    got.len()
}
fn original_assets(snapshot: &Value) -> Vec<Value> {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let row: CharacterRecord = serde_json::from_str(row.as_str().unwrap()).unwrap();
            let state = row.state().unwrap();
            json!({"id":row.id,"inventory":state["inventory"],"equipment":state["equipment"],
            "inventory_locks":state["inventory_locks"],"potion_cooldowns":state["potion_cooldowns"],"gold":state["gold"],"cera":state["cera"],
            "personal_cargo_items":state["personal_cargo_items"]})
        })
        .collect()
}

#[test]
#[ignore = "pinned actual source and native ordinary held recovery; disposable MySQL only"]
fn actual_source_ordinary_alchemy_tcp_sql() {
    let required = |name| std::env::var(name).expect("missing isolated environment");
    let source: Value = serde_json::from_slice(
        &std::fs::read(required("CSHARP_ORDINARY_ALCHEMY_SOURCE_JSON")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["AlchemyOnly"], true);
    assert_eq!(source["RustCommit"], required("RUST_COMMIT"));
    assert_eq!(source["Cases"].as_array().unwrap().len(), 29);
    let roles = source["Initial"]["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| serde_json::from_str::<CharacterRecord>(value.as_str().unwrap()).unwrap())
        .collect::<Vec<_>>();
    let mut levels = roles.iter().map(|role| role.level).collect::<Vec<_>>();
    levels.sort_unstable();
    assert_eq!(levels, [5, 80, 80]);
    let database = required("RUST_ORDINARY_ALCHEMY_DATABASE");
    let sql_user = required("RUST_ORDINARY_ALCHEMY_SQL_USER");
    let sql_password = required("RUST_AUTH_TEST_PASSWORD");
    let account = required("RUST_ORDINARY_ALCHEMY_ACCOUNT");
    let other_account = required("RUST_ORDINARY_ALCHEMY_OTHER_ACCOUNT");
    let password = required("RUST_ORDINARY_ALCHEMY_PASSWORD");
    let other_password = required("RUST_ORDINARY_ALCHEMY_OTHER_PASSWORD");
    let macs = [
        "RUST_ORDINARY_ALCHEMY_OWNER_MAC",
        "RUST_ORDINARY_ALCHEMY_SIBLING_MAC",
        "RUST_ORDINARY_ALCHEMY_PEER_MAC",
        "RUST_ORDINARY_ALCHEMY_RECONNECT_MAC",
    ]
    .map(required);
    assert!(
        database
            .strip_prefix("dnf100_alchemy_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(temporary(&sql_user, "cn100_audit_", 12) && temporary(&sql_password, "", 48));
    assert!(temporary(&account, "alchemy_", 8) && temporary(&other_account, "alchemypeer_", 8));
    assert!(temporary(&password, "", 48) && temporary(&other_password, "", 48));
    assert!(macs.iter().all(|v| temporary(v, "", 12)));
    assert_eq!(
        macs.iter().collect::<std::collections::BTreeSet<_>>().len(),
        4
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &sql_user,
                sql_password.clone(),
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
            .db_name(Some(database))
            .user(Some(sql_user))
            .pass(Some(sql_password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let cases = source["Cases"].as_array().unwrap();
    let clock = Arc::new(SystemHostClock);
    let first = clock.unix_millis().unwrap();
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut clients = BTreeMap::new();
    clients.insert(
        "owner",
        connect(address, &auth, &account, &password, &macs[0], first),
    );
    clients.insert(
        "sibling",
        connect(address, &auth, &account, &password, &macs[1], first),
    );
    clients.insert(
        "peer",
        connect(
            address,
            &auth,
            &other_account,
            &other_password,
            &macs[2],
            first,
        ),
    );
    let mut compared = 0;
    let mut consumed = 0;
    let mut rollbacks = 0;
    let mut consumed_by_item = BTreeMap::new();
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        println!("ALCHEMY_CASE {name}");
        if case["Wait"] == true {
            std::thread::sleep(Duration::from_millis(10200));
        }
        let now = clock.unix_millis().unwrap();
        let label = case["Label"].as_str().unwrap();
        if name == "disconnect" {
            let (old, new, mac_index) = ("owner", "reconnect", 3);
            drop(clients.remove(old).unwrap());
            std::thread::sleep(Duration::from_millis(600));
            for client in clients.values_mut() {
                assert!(scoped(client.probe(), true).is_empty());
            }
            clients.insert(
                new,
                connect(address, &auth, &account, &password, &macs[mac_index], now),
            );
            continue;
        }
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let setup = case["Setup"].as_bool().unwrap();
        let before = snapshot(&mut sql);
        if case["SqlFault"] == true {
            sql.query_drop("CREATE TABLE alchemy_attempts(marker INT NOT NULL) ENGINE=MyISAM")
                .unwrap();
            sql.query_drop("CREATE TRIGGER ordinary_alchemy_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO alchemy_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated alchemy failure'; END").unwrap();
        }
        let actual = clients
            .get_mut(label)
            .unwrap()
            .exchange(opcode, &decode(&case["Body"]));
        if opcode == 4 {
            let (owner, slot) = match label {
                "sibling" => (&account, 1),
                "peer" => (&other_account, 0),
                "owner" | "reconnect" => (&account, 0),
                _ => panic!("unexpected synthetic role"),
            };
            let selected = roles
                .iter()
                .find(|r| &r.account_id == owner && r.slot == slot)
                .unwrap();
            let mut ack = actual
                .iter()
                .filter(|f| f[0] == 1 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 4);
            let frame = ack.next().unwrap();
            assert!(ack.next().is_none());
            assert_eq!(frame[16], 1);
            assert_eq!(
                u16::from_le_bytes(frame[25..27].try_into().unwrap()),
                selected.id
            );
        }
        let own = scoped(actual, setup);
        if case["SqlFault"] == true {
            sql.query_drop("DROP TRIGGER ordinary_alchemy_fault")
                .unwrap();
            let attempts: u64 = sql
                .query_first("SELECT COUNT(*) FROM alchemy_attempts")
                .unwrap()
                .unwrap();
            assert_eq!(attempts, 1, "actual native alchemy save attempted");
            sql.query_drop("DROP TABLE alchemy_attempts").unwrap();
            rollbacks += 1;
        }
        compared += compare_frames(&own, &case["Own"]);
        for (key, want) in case["Peers"].as_object().unwrap() {
            let got = scoped(clients.get_mut(key.as_str()).unwrap().probe(), true);
            compared += compare_frames(&got, want);
        }
        let after = snapshot(&mut sql);
        if opcode == 44 && case["Success"] == false {
            assert_eq!(
                before, after,
                "native rejected recovery writes no physical state"
            );
            assert_eq!(
                case["Before"], case["After"],
                "source rejected recovery writes no physical state"
            );
        }
        if opcode == 44 && case["Success"] == true {
            let item = assert_alchemy_only_consumption(&before, &after, case);
            assert!(matches!(item, 1110 | 1111 | 1116 | 1117));
            *consumed_by_item.entry(item).or_insert(0) += 1;
            consumed += 1;
        }
        assert_eq!(
            original_assets(&after),
            original_assets(&case["After"]),
            "original stored assets remain source-identical"
        );
    }
    drop(clients);
    server.stop();
    assert_eq!((consumed, rollbacks), (8, 1));
    assert_eq!(
        consumed_by_item,
        BTreeMap::from([(1110, 2), (1111, 2), (1116, 2), (1117, 2)])
    );
    println!(
        "NATIVE_ORDINARY_ALCHEMY_PASS cases=29 consumed=8 each=2 rollback=1 levels=80,5 frames={compared}"
    );
}

fn assert_alchemy_only_consumption(before: &Value, after: &Value, case: &Value) -> i64 {
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + 1
    );
    for key in ["Accounts", "Globals", "Documents"] {
        assert!(
            before[key] == after[key],
            "alchemy unchanged unrelated physical data"
        );
    }
    let role_id = case["Role"].as_u64().unwrap() as u16;
    let body = decode(&case["Body"]);
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let rows_before = before["Characters"].as_array().unwrap();
    let rows_after = after["Characters"].as_array().unwrap();
    assert_eq!(rows_before.len(), rows_after.len());
    let mut changed = 0;
    let mut original_item = 0;
    for (a, b) in rows_before.iter().zip(rows_after) {
        let prior: CharacterRecord = serde_json::from_str(a.as_str().unwrap()).unwrap();
        let mut observed: CharacterRecord = serde_json::from_str(b.as_str().unwrap()).unwrap();
        if prior.id != role_id {
            assert!(
                prior == observed,
                "alchemy sibling/other owner row unchanged"
            );
            continue;
        }
        changed += 1;
        let mut old = prior.state().unwrap();
        let mut new = observed.state().unwrap();
        let mut expected = old
            .as_object_mut()
            .unwrap()
            .remove("inventory")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        let mut actual = new
            .as_object_mut()
            .unwrap()
            .remove("inventory")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert!(old == new, "alchemy no other role state effect");
        observed.state_json = prior.state_json.clone();
        assert!(
            prior == observed,
            "alchemy level and role attributes unchanged"
        );
        let pos = expected
            .iter()
            .position(|v| v[0].as_u64() == Some(u64::from(slot)))
            .unwrap();
        original_item = expected[pos][1].as_i64().unwrap();
        let count = expected[pos][2].as_i64().unwrap();
        assert!(count > 0);
        if count == 1 {
            expected.remove(pos);
        } else {
            expected[pos][2] = json!(count - 1);
        }
        expected.sort_by_key(|v| v[0].as_i64());
        actual.sort_by_key(|v| v[0].as_i64());
        assert!(
            expected == actual,
            "alchemy exactly one actual held stack count consumed"
        );
    }
    assert_eq!(changed, 1);
    original_item
}
