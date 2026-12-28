use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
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
fn selected_inventory(frames: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    frames
        .into_iter()
        .filter(|f| f[0] == 0 && op(f) == 13 && f.len() >= 19 && matches!(f[16], 1 | 3))
        .collect()
}
fn compare_frames(got: &[Vec<u8>], expected: &Value) -> usize {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        got.len(),
        expected.len(),
        "actual source aura response count"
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
        .map(|raw| {
            let role: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
            let state = role.state().unwrap();
            json!({"id":role.id,"owner":role.account_id,"level":role.level,"job":role.job,
            "inventory":state["inventory"],"equipment":state["equipment"],
            "avatar_inventory":state["avatar_inventory"],"worn_avatars":state["worn_avatars"],
            "avatar_dyes":state["avatar_dyes"],"ex_equip_slot_stat":state["ex_equip_slot_stat"],
            "inventory_locks":state["inventory_locks"],"gold":state["gold"],"cera":state["cera"]})
        })
        .collect()
}
fn success_guard(before: &Value, after: &Value, owner: u16, opcode: u16) {
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + 1
    );
    for k in ["Accounts", "Globals", "Documents"] {
        assert!(
            before[k] == after[k],
            "aura action unrelated physical state"
        );
    }
    let old = before["Characters"].as_array().unwrap();
    let new = after["Characters"].as_array().unwrap();
    assert_eq!(old.len(), new.len());
    let mut changed = 0;
    for (a, b) in old.iter().zip(new) {
        let prior: CharacterRecord = serde_json::from_str(a.as_str().unwrap()).unwrap();
        let mut observed: CharacterRecord = serde_json::from_str(b.as_str().unwrap()).unwrap();
        if prior.id != owner {
            assert!(prior == observed, "sibling role unchanged");
            continue;
        }
        changed += 1;
        let mut old_state = prior.state().unwrap();
        let mut next_state = observed.state().unwrap();
        let allow: &[&str] = if opcode == 857 {
            &["inventory", "ex_equip_slot_stat"]
        } else {
            &[
                "equipment",
                "avatar_inventory",
                "worn_avatars",
                "avatar_dyes",
            ]
        };
        for key in allow {
            old_state.as_object_mut().unwrap().remove(*key);
            next_state.as_object_mut().unwrap().remove(*key);
        }
        observed.state_json = prior.state_json.clone();
        assert!(
            prior == observed && old_state == next_state,
            "aura action other role attributes unchanged"
        );
    }
    assert_eq!(changed, 1);
}
#[test]
#[ignore = "actual pinned ordinary owned aura and original coupon, isolated source and native TCP/SQL"]
fn actual_source_ordinary_aura_tcp_sql() {
    let required = |name| std::env::var(name).expect("missing isolated environment");
    let source: Value = serde_json::from_slice(
        &std::fs::read(required("CSHARP_ORDINARY_AURA_SOURCE_JSON")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], required("RUST_COMMIT"));
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let owner_id = source["OwnerId"].as_u64().unwrap() as u16;
    let sibling_id = source["SiblingId"].as_u64().unwrap() as u16;
    assert_ne!(owner_id, sibling_id);
    let db = required("RUST_ORDINARY_AURA_DATABASE");
    let db_user = required("RUST_ORDINARY_AURA_SQL_USER");
    let sql_password = required("RUST_AUTH_TEST_PASSWORD");
    let account = required("RUST_ORDINARY_AURA_ACCOUNT");
    let password = required("RUST_ORDINARY_AURA_PASSWORD");
    let macs = [
        "RUST_ORDINARY_AURA_OWNER_MAC",
        "RUST_ORDINARY_AURA_RECONNECT_MAC",
    ]
    .map(required);
    assert!(
        db.strip_prefix("dnf100_aura_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(temporary(&db_user, "cn100_audit_", 12) && temporary(&sql_password, "", 48));
    assert!(temporary(&account, "aura_", 8) && temporary(&password, "", 48));
    assert!(macs.iter().all(|v| temporary(v, "", 12)) && macs[0] != macs[1]);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &db_user,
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
            .db_name(Some(db))
            .user(Some(db_user))
            .pass(Some(sql_password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let clock = Arc::new(SystemHostClock);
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
    let mut client = Some(connect(
        address,
        &auth,
        &account,
        &password,
        &macs[0],
        clock.unix_millis().unwrap(),
    ));
    let mut commits = 0;
    let mut rollback = 0;
    let mut frames = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        println!("AURA_CASE {label}");
        if label == "disconnect" {
            drop(client.take().unwrap());
            std::thread::sleep(Duration::from_millis(600));
            client = Some(connect(
                address,
                &auth,
                &account,
                &password,
                &macs[1],
                clock.unix_millis().unwrap(),
            ));
            continue;
        }
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&case["Body"]);
        let before = snapshot(&mut sql);
        if case["Fault"] == true {
            sql.query_drop("CREATE TABLE aura_attempts(marker INT NOT NULL) ENGINE=MyISAM")
                .unwrap();
            sql.query_drop("CREATE TRIGGER aura_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO aura_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated aura failure'; END").unwrap();
        }
        let actual = client.as_mut().unwrap().exchange(opcode, &body);
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER aura_fault").unwrap();
            let attempts: u64 = sql
                .query_first("SELECT COUNT(*) FROM aura_attempts")
                .unwrap()
                .unwrap();
            assert_eq!(attempts, 1, "actual native aura rollback attempted");
            sql.query_drop("DROP TABLE aura_attempts").unwrap();
            rollback += 1;
        }
        if opcode == 4 {
            let expected_id = if body[0] == 0 { owner_id } else { sibling_id };
            let mut ack = actual.iter().filter(|f| f[0] == 1 && op(f) == 4);
            let f = ack.next().unwrap();
            assert!(ack.next().is_none());
            assert_eq!(f[16], 1);
            assert_eq!(
                u16::from_le_bytes(f[25..27].try_into().unwrap()),
                expected_id
            );
            let inventory = selected_inventory(actual);
            // Preserve the original list-1 head and the actual avatar
            // snapshot separately, even for an empty sibling bag.
            assert_eq!(
                inventory.iter().map(|f| f[16]).collect::<Vec<_>>(),
                vec![1, 1, 3]
            );
            frames += compare_frames(&inventory, &case["Frames"]);
        } else if opcode == 7 {
            assert!(actual.iter().any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1));
        } else {
            let ack = actual
                .iter()
                .find(|f| f[0] == 1 && op(f) == opcode)
                .unwrap();
            assert_eq!(ack[16], u8::from(case["Saved"] == true));
            frames += compare_frames(&actual, &case["Frames"]);
        }
        let after = snapshot(&mut sql);
        if matches!(opcode, 19 | 857) {
            if case["Saved"] == true {
                success_guard(&before, &after, owner_id, opcode);
                commits += 1;
            } else {
                assert!(
                    before == after,
                    "native aura rejected/failed action physically unchanged"
                );
                assert!(
                    case["Before"] == case["After"],
                    "source aura rejected/failed action physically unchanged"
                );
            }
        }
        assert!(
            original_assets(&after) == original_assets(&case["After"]),
            "original held and worn aura state source-identical"
        );
    }
    assert_eq!((commits, rollback), (7, 1));
    drop(client);
    server.stop();
    println!(
        "NATIVE_ORDINARY_AURA_PASS cases=21 commits=7 rollback=1 instances=2 coupon=1 frames={frames}"
    );
}
