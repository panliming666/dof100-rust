use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

struct Clock(AtomicU64, AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.1.load(Ordering::SeqCst) as i64)
    }
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn try_frame(&mut self) -> io::Result<Vec<u8>> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head)?;
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..])?;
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
        Ok(frame)
    }
    fn frame(&mut self) -> Vec<u8> {
        self.try_frame().unwrap()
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
fn http_login(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    reply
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
    assert!(snapshot(sql) == *initial, "exact original physical seed");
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
            "actual N108 inflated body"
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

fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    connect_generated(auth_address, game_address, source, true)
}

fn connect_generated(
    auth_address: SocketAddr,
    game_address: SocketAddr,
    source: &Value,
    compare_source_response: bool,
) -> Client {
    assert_eq!(source["Index"], 0);
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    assert!(
        source["Account"] == account,
        "expected generated fixture identity"
    );
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    let reply = http_login(auth_address, &body);
    if compare_source_response {
        assert!(
            reply == decode(&source["Response"]),
            "actual synthetic HTTP login"
        );
    } else {
        // Extra native fault/recovery connection, not an original frame replay.
        assert!(
            reply.starts_with(b"HTTP/1.1 200 "),
            "actual generated owner login"
        );
    }
    let stream = TcpStream::connect(game_address).unwrap();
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
            .any(|frame| frame[0] == 1 && op(frame) == 1 && frame[16] == 1)
    );
    let roster = client.exchange(8, &[]);
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    client
}

fn scope(frame: &[u8], opcode: u16) -> bool {
    (frame[0] == 1 && op(frame) == opcode)
        || (frame[0] == 0
            && matches!(
                op(frame),
                707 | 708
                    | 13
                    | 1878
                    | 1879
                    | 1880
                    | 1882
                    | 1881
                    | 1883
                    | 1884
                    | 1970
                    | 1969
                    | 1763
            ))
}

fn check_heroes(frame: &[u8], region: u8) {
    assert_eq!((frame[0], op(frame)), (0, 1880));
    let count = u32::from_le_bytes(frame[20..24].try_into().unwrap()) as usize;
    assert!(count > 0);
    assert_eq!(frame.len(), 24 + 69 * count);
    for row in frame[24..].chunks_exact(69) {
        assert_eq!(row[0], region);
    }
}

#[test]
#[ignore = "actual original acquired introduction and own region views; Actions only"]
fn source_arad_region() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_REGION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["GiftObtained"], true);
    assert_eq!(source["Cases"], 17);
    let database = std::env::var("RUST_ARAD_REGION_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_region_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let world: Value =
        serde_json::from_str(source["Initial"]["Globals"].as_str().unwrap()).unwrap();
    let data = world["AdventureAccounts"].get(&owner).unwrap();
    let arad: Value = serde_json::from_str(data["AradState"].as_str().unwrap()).unwrap();
    assert_eq!(arad["TutorialGift"], true);
    assert_eq!(data["Materials"]["Ticket"], 10);
    let entries = source["Entries"].as_array().unwrap();
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let path = std::path::PathBuf::from(std::env::var("RUST_ARAD_REGION_EVIDENCE").unwrap())
        .with_file_name("region-activity-source.json");
    std::fs::write(&path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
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
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(path),
    )
    .unwrap();
    let mut clients: BTreeMap<String, Client> = BTreeMap::new();
    let mut proof = Vec::new();
    let mut compared = 0;
    let mut defenses = 0;
    for step in source["Steps"].as_array().unwrap() {
        let label = step["Label"].as_str().unwrap();
        if step["Disconnect"] == true {
            let mut client = clients.remove(label).unwrap();
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
            drop(client);
            std::thread::sleep(Duration::from_millis(1200));
            continue;
        }
        if !clients.contains_key(label) {
            let entry = entries.iter().find(|e| e["Label"] == label).unwrap();
            let now = entry["Now"].as_u64().unwrap();
            clock.0.store(now, Ordering::SeqCst);
            clock
                .1
                .store(1_000_000 + now - first_time, Ordering::SeqCst);
            clients.insert(label.to_owned(), connect(auth_address, address, entry));
        }
        let now = step["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        if step["Setup"] == true {
            let frames = clients.get_mut(label).unwrap().exchange(opcode, &body);
            let selected: Vec<_> = frames
                .iter()
                .filter(|f| f[0] == 0 && op(f) == 1880)
                .collect();
            let expected = step["Frames"].as_array().unwrap();
            assert_eq!(
                selected.len(),
                expected.len(),
                "actual default hero display"
            );
            for (f, want) in selected.iter().zip(expected) {
                compare_frame(f, want);
            }
            continue;
        }
        let name = step["Name"].as_str().unwrap();
        let before = snapshot(&mut sql);
        let frames = clients.get_mut(label).unwrap().exchange(opcode, &body);
        let actual: Vec<_> = frames.into_iter().filter(|f| scope(f, opcode)).collect();
        if step["NativeOnly"] == true {
            assert_eq!(actual.len(), 1, "unsupported region business {name}");
            assert_eq!(actual[0][..3], [1, opcode as u8, (opcode >> 8) as u8]);
            assert_eq!(&actual[0][16..], &[0, 1, 0]);
            defenses += 1;
        } else {
            let expected = step["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len(), "original region case {name}");
            for (frame, want) in actual.iter().zip(expected) {
                compare_frame(frame, want);
            }
            if step["Success"] == true {
                let hero = actual.iter().find(|f| f[0] == 0 && op(f) == 1880).unwrap();
                check_heroes(hero, step["Region"].as_u64().unwrap() as u8);
            }
            compared += 1;
        }
        let after = snapshot(&mut sql);
        assert!(before == after, "region display changed storage {name}");
        proof.push(json!({"Name":name,"FramesCompared":step["NativeOnly"]!=true,"FrameCount":actual.len(),"Before":before,"After":after,"Success":step["Success"],"NativeOnly":step["NativeOnly"],"Region":step["Region"]}));
    }
    assert_eq!((compared, defenses), (17, 5));
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::write(
        std::env::var("RUST_ARAD_REGION_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Compared":compared,"Defenses":defenses,"Cases":proof})).unwrap(),
    )
    .unwrap();
    println!(
        "NATIVE_ARAD_REGION_PASS cases=17 defenses=5 gift-source=true no-writes=true region-view=true"
    );
}

fn first_floor_owner_data(physical: &Value, owner: &str) -> Value {
    let world: Value = serde_json::from_str(physical["Globals"].as_str().unwrap()).unwrap();
    world["AdventureAccounts"][owner].clone()
}
fn first_floor_saved_arad(physical: &Value, owner: &str) -> Value {
    serde_json::from_str(
        first_floor_owner_data(physical, owner)["AradState"]
            .as_str()
            .unwrap(),
    )
    .unwrap()
}
fn assert_first_floor_only_arad(before: &Value, after: &Value, owner: &str, changed: bool) {
    let mut a: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let b: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    a["AdventureAccounts"][owner]["AradState"] = b["AdventureAccounts"][owner]["AradState"].clone();
    assert!(a == b, "unrelated owner world fields unchanged");
    for key in ["Accounts", "Characters", "Documents"] {
        assert!(
            before[key] == after[key],
            "unrelated physical rows unchanged"
        );
    }
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        i64::from(changed)
    );
}
fn assert_first_floor_boundary(before: &Value, after: &Value, owner: &str) {
    let mut a = first_floor_owner_data(before, owner);
    let b = first_floor_owner_data(after, owner);
    a["AradState"] = b["AradState"].clone();
    assert!(
        a == b,
        "connection cleanup cannot credit materials, coins, or other account state"
    );
    let mut old = first_floor_saved_arad(before, owner);
    let new = first_floor_saved_arad(after, owner);
    assert_eq!(old["Campaign"]["Runs"].as_array().unwrap().len(), 1);
    old["Campaign"]["Runs"] = json!([]);
    old["ActivePlayer"] = json!(0);
    assert!(old == new, "only the current ordinary visit is canceled");
}
fn wait_first_floor_retirement(
    game: &NativeGameServer,
    sql: &mut Conn,
    owner: &str,
    role: u16,
    expect_cleared: bool,
) -> Value {
    for _ in 0..250 {
        if !game.is_online(role).unwrap() {
            let physical = snapshot(sql);
            let state = first_floor_saved_arad(&physical, owner);
            let empty = state["ActivePlayer"] == 0 && state["Campaign"]["Runs"] == json!([]);
            if empty == expect_cleared {
                return physical;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("actual owner boundary failed to complete")
}
fn first_floor_fail(client: &mut Client, opcode: u16, body: &[u8], code: u8) {
    let frames = client.exchange(opcode, body);
    let replies: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == opcode)
        .collect();
    assert_eq!(replies.len(), 1);
    assert_eq!(&replies[0][16..], &[0, code, 0]);
}

#[test]
#[ignore = "actual fd72 source-created owner / C1800 region and real source C1793/1794/C7/C3/transport/reconnect fixture; dedicated SQL/TCP"]
fn source_arad_first_floor_native_lifecycle() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_REGION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["FirstFloor"], true);
    assert_eq!(source["GiftObtained"], true);
    assert!(
        source["Settings"]["Events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["Enabled"] == false)
    );
    let database = std::env::var("RUST_ARAD_FIRST_FLOOR_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_first_floor_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let rows = source["Initial"]["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    let role: CharacterRecord = serde_json::from_str(rows[0].as_str().unwrap()).unwrap();
    assert_eq!(role.account_id, owner);
    let entries = source["Entries"].as_array().unwrap();
    let steps = source["Steps"].as_array().unwrap();
    let normal_body = decode(&steps.iter().find(|s| s["Name"] == "normal-start").unwrap()["Body"]);
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let path = std::path::PathBuf::from(std::env::var("CSHARP_ARAD_REGION_JSON").unwrap())
        .with_file_name("first-floor-activity-source.json");
    std::fs::write(&path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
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
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(path.clone()),
    )
    .unwrap();

    let mut clients: BTreeMap<String, Client> = BTreeMap::new();
    let mut starts = 0;
    let mut ends = 0;
    let mut rejects = 0;
    let mut boundaries = 0;
    for (index, step) in steps.iter().enumerate() {
        let label = step["Label"].as_str().unwrap();
        if !clients.contains_key(label) {
            let entry = entries.iter().find(|e| e["Label"] == label).unwrap();
            let at = entry["Now"].as_u64().unwrap();
            clock.0.store(at, Ordering::SeqCst);
            clock.1.store(1_000_000 + at - first_time, Ordering::SeqCst);
            clients.insert(label.to_owned(), connect(auth_address, address, entry));
        }
        let mut now = step["Now"].as_u64().unwrap();
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        println!("NATIVE_ARAD_FIRST_FLOOR_CASE step={index} opcode={opcode}");
        // Use the actual source entry UTC second, not a seeded arbitrary
        // time. Source measured Before/After intervals delimit that sample.
        if step["Success"] == true && opcode == 1793 {
            let run = first_floor_saved_arad(&step["After"], &owner);
            let actual = run["Campaign"]["Runs"][0]["StartedAt"].as_u64().unwrap();
            assert!(now / 1000 <= actual && actual <= step["End"].as_u64().unwrap() / 1000);
            now = now.max(actual * 1000);
        }
        if step["Success"] == true && opcode == 1794 {
            let actual = first_floor_saved_arad(&step["Before"], &owner);
            let started = actual["Campaign"]["Runs"][0]["StartedAt"].as_u64().unwrap();
            let frame = decode(&step["Frames"].as_array().unwrap()[3]);
            let elapsed = u32::from_le_bytes(frame[19..23].try_into().unwrap());
            let actual = started + u64::from(elapsed);
            assert!(now / 1000 <= actual && actual <= step["End"].as_u64().unwrap() / 1000);
            now = now.max(actual * 1000);
        }
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        if step["Setup"] == true {
            let frames = clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&step["Body"]));
            let actual: Vec<_> = frames
                .iter()
                .filter(|f| f[0] == 0 && op(f) == 1880)
                .collect();
            let expected = step["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len());
            for (f, want) in actual.iter().zip(expected) {
                compare_frame(f, want);
            }
            if opcode == 1715 {
                let before = snapshot(&mut sql);
                // Original region view is still default; exact known start
                // body alone cannot acquire authority.
                first_floor_fail(clients.get_mut(label).unwrap(), 1793, &normal_body, 1);
                assert!(snapshot(&mut sql) == before);
            }
            continue;
        }

        let before = snapshot(&mut sql);
        assert!(
            first_floor_saved_arad(&before, &owner)
                == first_floor_saved_arad(&step["Before"], &owner),
            "native actual owner Arad state before source step"
        );
        if step["Boundary"] == true && matches!(opcode, 0 | 3) {
            let mut c = clients.remove(label).unwrap();
            if opcode == 3 {
                c.send(3, &[0]);
                let frame = c.frame();
                assert_eq!((frame[0], op(&frame)), (1, 3));
                assert_eq!(&frame[16..], &[1, 0, 0, 0, 0]);
            }
            drop(c);
            let after = wait_first_floor_retirement(&game, &mut sql, &owner, role.id, true);
            assert_first_floor_boundary(&before, &after, &owner);
            assert!(
                first_floor_saved_arad(&after, &owner)
                    == first_floor_saved_arad(&step["After"], &owner)
            );
            boundaries += 1;
            continue;
        }

        let c = clients.get_mut(label).unwrap();
        let frames = c.exchange(opcode, &decode(&step["Body"]));
        let actual: Vec<_> = if opcode == 7 {
            frames
                .into_iter()
                .filter(|f| f[0] == 1 && op(f) == 7)
                .collect()
        } else {
            frames.into_iter().filter(|f| scope(f, opcode)).collect()
        };
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "source first-floor publication count"
        );
        for (f, want) in actual.iter().zip(expected) {
            compare_frame(f, want);
        }
        let after = snapshot(&mut sql);
        assert!(
            first_floor_saved_arad(&after, &owner)
                == first_floor_saved_arad(&step["After"], &owner),
            "native actual owner Arad state after source step"
        );
        if step["Boundary"] == true {
            assert_first_floor_boundary(&before, &after, &owner);
            assert!(!game.is_online(role.id).unwrap());
            boundaries += 1;
        } else if matches!(opcode, 1793 | 1794) {
            let success = step["Success"] == true;
            assert_first_floor_only_arad(&before, &after, &owner, success);
            if success && opcode == 1793 {
                starts += 1;
                // Explicit exclusions. Never allow client result 1, foreign
                // party/region or direct C4 to convert a real active run.
                first_floor_fail(c, 1794, &1u32.to_le_bytes(), 1);
                assert!(snapshot(&mut sql) == after);
                first_floor_fail(c, 4, &[0, 0], 20);
                assert!(snapshot(&mut sql) == after);
            } else if success {
                ends += 1;
            } else {
                rejects += 1;
            }
        } else {
            assert!(after == before, "original region view read only");
        }
    }
    assert_eq!((starts, ends, rejects, boundaries), (6, 3, 2, 3));

    // Extra local native SQL fault/recovery after the original sequence. The
    // run is genuinely admitted through C1793. We never seed an active run.
    println!("NATIVE_ARAD_FIRST_FLOOR_CASE stage=cleanup-fault");
    let mut c = clients.remove("after-transport").unwrap();
    let before = snapshot(&mut sql);
    let started = c.exchange(1793, &normal_body);
    assert!(
        started
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1793 && f[16] == 1)
    );
    let pending_run = snapshot(&mut sql);
    assert_first_floor_only_arad(&before, &pending_run, &owner, true);
    // Use the actual newly admitted source-shaped run, never insert a
    // malformed run into SQL. Each detached near-legacy snapshot must
    // reject both ownership observation and connection cleanup.
    let genuine = store.account_snapshot(&owner).unwrap();
    let physical = genuine.characters.iter().find(|r| r.id == role.id).unwrap();
    let arad = first_floor_saved_arad(&pending_run, &owner);
    let now = (clock.0.load(Ordering::SeqCst) / 1000) as i64;
    assert_eq!(
        dof100_native_host::adventure_day::pending_first_floor_owner(&genuine),
        Some(role.id)
    );
    assert!(
        dof100_native_host::adventure_day::prepare_first_floor_connection_cleanup(
            &genuine, physical, now, false,
        )
        .unwrap()
        .is_some()
    );
    let run_day = arad["Campaign"]["Runs"][0]["Day"].as_i64().unwrap();
    let power = arad["Campaign"]["Runs"][0]["Power"].as_i64().unwrap();
    let mut alternate_traits = arad["Campaign"]["Runs"][0]["Attributes"].clone();
    alternate_traits[0] = json!(if alternate_traits[0] == 1 { 2 } else { 1 });
    let bad = [
        ("/Campaign/Runs/0", "UnmappedLegacyRun", json!(true)),
        (
            "/Campaign/Runs/0/Seats/0",
            "UnmappedLegacySeat",
            json!(true),
        ),
        ("/Campaign/Runs/0/Seats/1", "UnmappedEmptySeat", json!(true)),
        ("/Current", "UnmappedLegacyPreset", json!(true)),
        ("/Current/Seats/0", "UnmappedCurrentSeat", json!(true)),
        ("/Campaign/Runs/0", "Day", json!(-1)),
        ("/Campaign/Runs/0", "Week", json!(-1)),
        ("/Campaign/Runs/0", "Day", json!(run_day + 1)),
        ("/Campaign", "Day", json!(run_day + 1)),
        ("/Campaign", "Week", json!(-1)),
        ("/Campaign/Runs/0", "Attributes", json!([0, 15, 20])),
        ("/Campaign/Runs/0", "Attributes", alternate_traits),
        ("/Campaign/Runs/0", "Power", json!(-1)),
        ("/Campaign/Runs/0", "Power", json!(power + 1)),
        ("/Campaign/Runs/0", "Matches", json!(-1)),
        ("/Campaign/Runs/0", "Matches", json!(4)),
        ("/Campaign/Runs/0", "MatchedMembers", json!(2)),
        ("/Campaign/Runs/0", "StartedAt", json!(0)),
        ("/Campaign", "LastCleared", json!(1)),
        ("/Current", "Name", json!("not-the-original-preset")),
        ("", "ActivePlayer", json!(0)),
    ];
    assert_eq!(bad.len(), 21);
    for (path, field, value) in bad {
        let mut changed = arad.clone();
        changed.pointer_mut(path).unwrap()[field] = value;
        let mut detached = genuine.clone();
        detached.globals["AdventureAccounts"][&owner]["AradState"] = json!(changed.to_string());
        let unchanged = detached.globals.clone();
        assert_eq!(
            dof100_native_host::adventure_day::pending_first_floor_owner(&detached),
            None,
            "near-legacy run cannot become a cleanup witness"
        );
        for connected in [false, true] {
            assert!(
                dof100_native_host::adventure_day::prepare_first_floor_connection_cleanup(
                    &detached, physical, now, connected,
                )
                .unwrap()
                .is_none(),
                "near-legacy run cannot be cleared"
            );
        }
        assert!(
            detached.globals == unchanged,
            "detached legacy input preserved"
        );
    }
    let mut foreign = physical.clone();
    foreign.account_id.push_str("-unowned");
    assert!(
        dof100_native_host::adventure_day::prepare_first_floor_connection_cleanup(
            &genuine, &foreign, now, true,
        )
        .unwrap()
        .is_none()
    );
    assert!(
        snapshot(&mut sql) == pending_run,
        "negative observations never alter real run"
    );
    sql.query_drop("CREATE TRIGGER arad_first_floor_cleanup_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated first floor cleanup fault'").unwrap();
    drop(c);
    let retained = wait_first_floor_retirement(&game, &mut sql, &owner, role.id, false);
    assert!(
        retained == pending_run,
        "failed real connection cleanup keeps exact source-shaped run"
    );
    sql.query_drop("DROP TRIGGER arad_first_floor_cleanup_fault")
        .unwrap();

    let original = entries
        .iter()
        .find(|e| e["Label"] == "after-transport")
        .unwrap();
    println!("NATIVE_ARAD_FIRST_FLOOR_CASE stage=recovery");
    let mut recovered = connect_generated(auth_address, address, original, false);
    // Invalid selection does not trigger orphan cleanup.
    first_floor_fail(&mut recovered, 4, &[255, 255], 20);
    assert!(snapshot(&mut sql) == retained);
    let valid = recovered.exchange(4, &[0, 0]);
    assert!(valid.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
    recovered.exchange(1715, &[0; 16]);
    let repaired = snapshot(&mut sql);
    assert_first_floor_boundary(&retained, &repaired, &owner);
    // Fresh legitimate view and another actual start/stop demonstrate no
    // stranded owner, still no reward.
    recovered.exchange(1800, &[1]);
    let accepted = recovered.exchange(1793, &normal_body);
    assert!(
        accepted
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1793 && f[16] == 1)
    );
    let stopped = recovered.exchange(1794, &[2, 0, 0, 0]);
    assert!(
        stopped
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1794 && f[16] == 1)
    );
    drop(recovered);
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::remove_file(path).unwrap();
    println!(
        "NATIVE_ARAD_FIRST_FLOOR_PASS starts=6 stops=3 duplicates=2 boundaries=3 owner-recovery=true invalid-admission-zero=true legacy-rejects=21 rewards=false"
    );
}
