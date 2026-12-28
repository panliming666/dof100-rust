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
    assert!(
        reply == decode(&source["Response"]),
        "actual synthetic HTTP login"
    );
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
