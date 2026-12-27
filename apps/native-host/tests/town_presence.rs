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
fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    let reply = http_login(auth_address, &decode(&source["LoginBody"]));
    assert_eq!(reply, decode(&source["LoginReply"]), "actual HTTP login");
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
    let welcome = client.frame();
    assert_eq!(welcome[..3], [1, 1, 0]);
    assert_eq!(
        u32::from_le_bytes(welcome[21..25].try_into().unwrap()),
        source["Peer"].as_u64().unwrap() as u32
    );
    let mut report = vec![0; 8];
    report.extend_from_slice(b"aabbccddee10");
    client.send(585, &report);
    let account = source["Account"].as_str().unwrap();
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
    assert!(roster.iter().any(|frame| frame[0] == 0 && op(frame) == 2));
    let visibility: Vec<_> = roster.iter().filter(|f| op(f) == 108).collect();
    let expected = source["RosterFrames"].as_array().unwrap();
    assert_eq!(visibility.len(), expected.len());
    for (frame, want) in visibility.iter().zip(expected) {
        compare_frame(frame, want);
    }
    client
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

fn scoped(frames: &[Vec<u8>], opcode: u16) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| !matches!(opcode, 4 | 7) && f[0] == 0 && matches!(op(f), 2 | 6 | 22 | 23 | 24))
        .collect()
}
#[test]
#[ignore = "actual pinned C# TCP and native multi-session TCP plus isolated SQL; Actions only"]
fn source_town_presence() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_PRESENCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 27);
    let database = std::env::var("RUST_TOWN_PRESENCE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_presence_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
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
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let first_time = source["Cases"][0]["Now"].as_u64().unwrap();
    let activity = source["Settings"].to_string();
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_TOWN_PRESENCE_EVIDENCE").unwrap())
            .with_file_name("activities-source.json");
    std::fs::write(&config_path, activity).unwrap();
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
        Some(config_path),
    )
    .unwrap();
    let mut clients: BTreeMap<String, Client> = BTreeMap::new();
    let mut evidence = Vec::new();
    for case in source["Cases"].as_array().unwrap() {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        if name == "alien-receives-disconnect" {
            drop(clients.remove("owner").unwrap());
            std::thread::sleep(Duration::from_millis(1200));
        }
        if !clients.contains_key(label) {
            let fixture = source["Sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["Label"] == label)
                .unwrap();
            clients.insert(label.to_owned(), connect(auth_address, address, fixture));
        }
        let before = snapshot(&mut sql);
        let frames = if opcode == 637 {
            clients.get_mut(label).unwrap().probe()
        } else {
            clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&case["Body"]))
        };
        let actual = scoped(&frames, opcode);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{name}: actual opcodes {:?}",
            actual.iter().map(|f| op(f)).collect::<Vec<_>>()
        );
        for (frame, want) in actual.iter().zip(expected) {
            compare_frame(frame, want);
        }
        if opcode == 637 {
            let keys: Vec<_> = actual.iter().map(|f| op(f)).collect();
            match name {
                "owner-receives-alien"
                | "alien-receives-rejoin"
                | "alien-receives-reselect"
                | "alien-receives-reconnect" => assert_eq!(keys, [2, 2, 24]),
                "alien-receives-leave"
                | "alien-receives-roster-leave"
                | "alien-receives-disconnect" => assert_eq!(keys, [6, 24]),
                "alien-receives-movement" => assert_eq!(keys, [22]),
                _ => assert!(keys.is_empty(), "{name}: unexpected public scene"),
            }
        }
        let after = snapshot(&mut sql);
        if opcode == 35 || opcode == 637 {
            assert_eq!(
                before, after,
                "{name}: notifications do not mutate durable state"
            );
        }
        evidence.push(json!({"Name":name,"Label":label,"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    let party_cases = source["PartyCases"].as_array().unwrap();
    assert_eq!(party_cases.len(), 39);
    let mut party_evidence = Vec::new();
    let mut invite_at = 0;
    for case in party_cases {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        if name == "invite-before-timeout" {
            invite_at = now;
        }
        if name == "actual-60s-timeout" {
            assert!(now - invite_at >= 60_000);
        }
        if name == "disconnected-inviter-expired" {
            drop(clients.remove("private").unwrap());
            std::thread::sleep(Duration::from_millis(1200));
        }
        let before = snapshot(&mut sql);
        let frames = if opcode == 637 {
            clients.get_mut(label).unwrap().probe()
        } else {
            clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&case["Body"]))
        };
        let scoped = frames
            .iter()
            .filter(|f| {
                (f[0] == 0 && matches!(op(f), 7..=9)) || (f[0] == 1 && matches!(op(f), 10 | 11))
            })
            .collect::<Vec<_>>();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            scoped.len(),
            expected.len(),
            "{name}: actual {:?}",
            scoped
                .iter()
                .map(|f| (f[0], op(f), &f[16..]))
                .collect::<Vec<_>>()
        );
        for (frame, want) in scoped.iter().zip(expected) {
            compare_frame(frame, want);
            assert_ne!(
                (frame[0], op(frame)),
                (0, 9),
                "no membership before acceptance"
            );
        }
        let after = snapshot(&mut sql);
        if matches!(opcode, 10 | 11 | 637) {
            assert_eq!(
                case["Before"], case["After"],
                "{name}: original durable state"
            );
            assert_eq!(before, after, "{name}: native durable state");
        }
        party_evidence.push(json!({"Name":name,"Label":label,"Frames":scoped.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    println!(
        "NATIVE_PARTY_INVITATION_PASS cases=39 actual-source-expiry=true SQL=actual TCP=actual no-membership=true"
    );
    let membership = source["MembershipCases"].as_array().unwrap();
    assert_eq!(membership.len(), 26);
    let mut membership_evidence = Vec::new();
    for case in membership {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        let before = snapshot(&mut sql);
        let frames = if opcode == 637 {
            clients.get_mut(label).unwrap().probe()
        } else {
            clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&case["Body"]))
        };
        let scoped = frames
            .iter()
            .filter(|f| {
                (f[0] == 0 && matches!(op(f), 7..=9 | 11 | 26))
                    || (f[0] == 1 && matches!(op(f), 10..=13))
            })
            .collect::<Vec<_>>();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            scoped.len(),
            expected.len(),
            "{name}: actual {:?}",
            scoped
                .iter()
                .map(|f| (f[0], op(f), &f[16..]))
                .collect::<Vec<_>>()
        );
        for (frame, want) in scoped.iter().zip(expected) {
            compare_frame(frame, want);
        }
        let after = snapshot(&mut sql);
        if matches!(opcode, 10..=13 | 637) {
            assert_eq!(
                case["Before"], case["After"],
                "{name}: original durable state"
            );
            assert_eq!(before, after, "{name}: native durable state");
        }
        if name == "leader-receives-member" {
            let before_guard = snapshot(&mut sql);
            let denied = clients
                .get_mut("reconnect")
                .unwrap()
                .exchange(16, &[3, 0, 0, 0, 0]);
            let reply = denied
                .iter()
                .filter(|f| f[0] == 1 && op(f) == 16)
                .collect::<Vec<_>>();
            assert_eq!(reply.len(), 1);
            assert_eq!(&reply[0][16..], &[0, 20, 0]);
            assert!(
                !denied
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 28 | 29 | 36)),
                "group must not start a solo map"
            );
            assert_eq!(snapshot(&mut sql), before_guard);
            println!("NATIVE_PARTY_SOLO_ADMISSION_CLOSED_PASS");
        }
        membership_evidence.push(json!({"Name":name,"Label":label,"Frames":scoped.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    println!("NATIVE_PARTY_MEMBERSHIP_PASS cases=26 SQL=actual TCP=actual no-udp-reports=true");
    let endpoint_cases = source["EndpointCases"].as_array().unwrap();
    assert_eq!(endpoint_cases.len(), 47);
    let mut endpoint_evidence = Vec::new();
    for case in endpoint_cases {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        if name == "endpoint-disconnect-remaining" {
            drop(clients.remove("alien").unwrap());
            std::thread::sleep(Duration::from_millis(1200));
        }
        if !clients.contains_key(label) {
            let fixture = source["Sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["Label"] == label)
                .unwrap();
            clients.insert(label.to_owned(), connect(auth_address, address, fixture));
        }
        let before = snapshot(&mut sql);
        let frames = if opcode == 637 {
            clients.get_mut(label).unwrap().probe()
        } else {
            clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&case["Body"]))
        };
        let scoped = frames
            .iter()
            .filter(|f| {
                (f[0] == 0 && matches!(op(f), 7..=9 | 11 | 26))
                    || (f[0] == 1 && matches!(op(f), 2 | 10..=13))
            })
            .collect::<Vec<_>>();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            scoped.len(),
            expected.len(),
            "{name}: actual {:?}",
            scoped
                .iter()
                .map(|f| (f[0], op(f), &f[16..]))
                .collect::<Vec<_>>()
        );
        for (frame, want) in scoped.iter().zip(expected) {
            compare_frame(frame, want);
        }
        let after = snapshot(&mut sql);
        if matches!(opcode, 2 | 10..=13 | 637) {
            assert_eq!(
                case["Before"], case["After"],
                "{name}: original durable state"
            );
            assert_eq!(before, after, "{name}: native durable state");
        }
        endpoint_evidence.push(json!({"Name":name,"Label":label,"Frames":scoped.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    println!(
        "NATIVE_PARTY_ENDPOINT_PASS cases=47 actual-loopback-reports=true SQL=actual TCP=actual"
    );
    let scene_cases = source["ScenePartyCases"].as_array().unwrap();
    assert_eq!(scene_cases.len(), 32);
    let mut scene_evidence = Vec::new();
    for case in scene_cases {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
        let before = snapshot(&mut sql);
        let frames = if opcode == 637 {
            clients.get_mut(label).unwrap().probe()
        } else {
            clients
                .get_mut(label)
                .unwrap()
                .exchange(opcode, &decode(&case["Body"]))
        };
        let scoped = frames
            .iter()
            .filter(|f| {
                (f[0] == 0 && matches!(op(f), 2 | 6 | 7 | 9 | 11 | 22..=24 | 26 | 153))
                    || (f[0] == 1 && matches!(op(f), 10 | 11 | 13))
            })
            .collect::<Vec<_>>();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            scoped.len(),
            expected.len(),
            "{name}: actual keys {:?}",
            scoped.iter().map(|f| (f[0], op(f))).collect::<Vec<_>>()
        );
        for (frame, want) in scoped.iter().zip(expected) {
            compare_frame(frame, want);
        }
        let after = snapshot(&mut sql);
        if opcode != 36 {
            assert_eq!(
                case["Before"], case["After"],
                "{name}: original durable state"
            );
            assert_eq!(before, after, "{name}: native durable state");
        }
        scene_evidence.push(json!({"Name":name,"Label":label,"Frames":scoped.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    println!("NATIVE_PARTY_SCENE_REALTIME_PASS cases=32 SQL=actual TCP=actual");
    // A documentation-only non-loopback address is packet data, not a
    // network destination. The unverified route may not open a new party.
    let before = snapshot(&mut sql);
    let mut outside = decode(
        &endpoint_cases
            .iter()
            .find(|c| c["Name"] == "owner-restores-report")
            .unwrap()["Body"],
    );
    outside[1..5].copy_from_slice(&[192, 0, 2, 1]);
    let ack = clients.get_mut("reconnect").unwrap().exchange(2, &outside);
    assert!(
        ack.iter()
            .any(|f| f[0] == 1 && op(f) == 2 && f[16..] == [1])
    );
    let mut create = [0; 15];
    create[1] = 1;
    create[2] = 4;
    let refused = clients.get_mut("reconnect").unwrap().exchange(12, &create);
    assert!(
        refused
            .iter()
            .any(|f| f[0] == 1 && op(f) == 12 && f[16..] == [0, 20, 0])
    );
    assert!(
        !refused
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 9 | 11 | 26))
    );
    assert!(
        !clients
            .get_mut("fresh-alien")
            .unwrap()
            .probe()
            .iter()
            .any(|f| f[0] == 0 && op(f) == 11)
    );
    assert_eq!(snapshot(&mut sql), before);
    println!("NATIVE_PARTY_NON_LOOPBACK_REPORT_CLOSED_PASS");
    assert_eq!(game.peer_delivery_failures(), 0);
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::write(
        std::env::var("RUST_TOWN_PRESENCE_EVIDENCE").unwrap(),
        serde_json::to_vec(
            &json!({"Cases":evidence,"PartyCases":party_evidence,"MembershipCases":membership_evidence,"EndpointCases":endpoint_evidence,"ScenePartyCases":scene_evidence,"PeerDeliveryFailures":0}),
        )
        .unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_PRESENCE_PASS cases=27 SQL=actual TCP=actual");
}
