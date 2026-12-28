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
        self.try_send(opcode, body).unwrap();
    }
    fn try_send(&mut self, opcode: u16, body: &[u8]) -> io::Result<()> {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet)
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
fn assert_equal_payload(actual: &[u8], expected: &[u8], label: &str, opcode: u16) {
    let offset = actual
        .iter()
        .zip(expected)
        .position(|(a, b)| a != b)
        .unwrap_or(actual.len().min(expected.len()));
    assert!(
        actual == expected,
        "dual frame mismatch case={label} opcode={opcode} offset={offset} actual_len={} expected_len={}",
        actual.len(),
        expected.len()
    );
}

fn compare_frame(actual: &[u8], source: &Value, label: &str) {
    let mut expected = decode(source);
    // Verify exact body; diagnostics are comparison categories/positions only.
    // Every actual frame's sequence/checksum were checked in Client::frame.
    if actual[15] == 1 {
        use flate2::read::ZlibDecoder;
        assert_eq!(expected[15], 1);
        let decompress = |f: &[u8]| {
            let mut output = Vec::new();
            ZlibDecoder::new(&f[16..]).read_to_end(&mut output).unwrap();
            output
        };
        assert_equal_payload(
            &decompress(actual),
            &decompress(&expected),
            label,
            op(actual),
        );
        assert_eq!(&actual[..3], &expected[..3]);
        return;
    }
    assert_eq!(actual[15], 0);
    assert_eq!(expected[15], 0);
    assert_equal_payload(&actual[16..], &expected[16..], label, op(actual));
    expected[11..13].copy_from_slice(&actual[11..13]);
    let checksum = dof100_wire::checksum(&expected[11..]);
    expected[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_equal_payload(actual, &expected, label, op(actual));
}

fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    let index = source["Index"].as_u64().unwrap();
    assert!(index <= 1);
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var(if index == 0 {
        "CN100_TEST_GAME_MAC"
    } else {
        "CN100_TEST_GAME_MAC2"
    })
    .unwrap();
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
    frame[0] == 1 && op(frame) == opcode || peer_notice(frame, opcode == 783)
}

fn peer_notice(frame: &[u8], weekly: bool) -> bool {
    frame[0] == 0
        && match weekly {
            true => op(frame) == 708,
            false => matches!(op(frame), 1878 | 1879),
        }
}

fn closed(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::BrokenPipe
    )
}

fn fault_exchange(client: &mut Client, opcode: u16, body: &[u8]) -> (Vec<Vec<u8>>, bool) {
    client.send(opcode, body);
    if let Err(error) = client.try_send(637, &[]) {
        assert!(closed(&error), "unexpected fault transport result");
        return (vec![], true);
    }
    let mut frames = Vec::new();
    for _ in 0..512 {
        match client.try_frame() {
            Ok(frame) if frame[0] == 1 && op(&frame) == 637 => return (frames, false),
            Ok(frame) => frames.push(frame),
            Err(error) if closed(&error) => return (frames, true),
            Err(_) => panic!("unexpected fault transport result"),
        }
    }
    panic!("fault barrier missing");
}

fn snapshot_world(snapshot: &Value) -> Value {
    serde_json::from_str(snapshot["Globals"].as_str().unwrap()).unwrap()
}

fn arad_state(world: &Value, owner: &str) -> Value {
    serde_json::from_str(
        world["AdventureAccounts"][owner]["AradState"]
            .as_str()
            .unwrap(),
    )
    .unwrap()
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
#[ignore = "actual original authenticated dual owner preferences; Actions only"]
fn source_arad_dual_prefs() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_DUAL_PREFS_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let weekly = source["Weekly"] == true;
    assert_eq!(
        weekly,
        std::env::var("ARAD_DUAL_WEEKLY_MODE").as_deref() == Ok("1")
    );
    let skill_scope = source["SkillScope"].as_bool().unwrap();
    let budget = source["SkillBudget"].as_i64().unwrap();
    if skill_scope {
        assert!((1..=40).contains(&budget));
    }
    let expected_cases = if skill_scope { 17 } else { 12 };
    let expected_notices = if skill_scope { 9 } else { 6 };
    assert_eq!(source["Cases"].as_u64().unwrap(), expected_cases);
    assert_eq!(source["PeerNotices"].as_u64().unwrap(), expected_notices);
    assert_eq!(source["PrewarmNoRewards"], true);
    let database = std::env::var("RUST_ARAD_DUAL_PREFS_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_dual_prefs_rust_")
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
    assert_eq!(arad["TutorialGift"], false);
    assert_eq!(arad["Recruited"], false);
    assert_eq!(arad["Roster"]["Mercenaries"].as_array().unwrap().len(), 0);
    assert_eq!(arad["Roster"]["Capsules"], 0);
    assert_eq!(data["Materials"]["Ticket"], 0);
    assert_eq!(data["Coins"], 0);
    let entries = source["Entries"].as_array().unwrap();
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let path = std::path::PathBuf::from(std::env::var("RUST_ARAD_DUAL_PREFS_EVIDENCE").unwrap())
        .with_file_name("dual-prefs-activity-source.json");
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
    let mut peer_notices = 0;
    for step in source["Steps"].as_array().unwrap() {
        let label = step["Label"].as_str().unwrap();
        if step["Disconnect"] == true {
            let mut client = clients.remove(label).unwrap();
            let _ = client.probe();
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
            if opcode == 4 {
                assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
            }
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
                compare_frame(f, want, &format!("setup-{label}-{opcode}"));
                if opcode == 4 {
                    check_heroes(f, 0);
                }
            }
            continue;
        }
        let name = step["Name"].as_str().unwrap();
        let peer_label = step["PeerLabel"].as_str();
        if let Some(other) = peer_label {
            let _ = clients.get_mut(other).unwrap().probe();
        }
        let before = snapshot(&mut sql);
        let body = decode(&step["Body"]);
        let (frames, was_closed) = if step["Fault"] == true {
            sql.query_drop("CREATE TRIGGER arad_dual_pref_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated preference save failure'").unwrap();
            let result = fault_exchange(clients.get_mut(label).unwrap(), opcode, &body);
            sql.query_drop("DROP TRIGGER arad_dual_pref_fault").unwrap();
            assert_eq!(result.1, step["Closed"].as_bool().unwrap(), "fault closure");
            if result.1 {
                drop(clients.remove(label).unwrap());
                std::thread::sleep(Duration::from_millis(1200));
            }
            result
        } else {
            (
                clients.get_mut(label).unwrap().exchange(opcode, &body),
                false,
            )
        };
        let actual: Vec<_> = frames.into_iter().filter(|f| scope(f, opcode)).collect();
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "preference owner frame count {name}"
        );
        for (frame, want) in actual.iter().zip(expected) {
            compare_frame(frame, want, name);
        }
        if let Some(other) = peer_label {
            let all = clients.get_mut(other).unwrap().probe();
            let actual_peer: Vec<_> = if step["Fault"] == true {
                all.into_iter()
                    .filter(|frame| peer_notice(frame, weekly))
                    .collect()
            } else {
                all
            };
            let expected_peer = step["PeerFrames"].as_array().unwrap();
            assert_eq!(
                actual_peer.len(),
                expected_peer.len(),
                "peer notice count {name}"
            );
            for (frame, want) in actual_peer.iter().zip(expected_peer) {
                compare_frame(frame, want, name);
                assert!(
                    peer_notice(frame, weekly),
                    "unexpected preference peer frame {name}"
                );
                peer_notices += 1;
            }
        }
        let after = snapshot(&mut sql);
        let mut prior_world = snapshot_world(&before);
        let next_world = snapshot_world(&after);
        let expected_old = snapshot_world(&step["Before"]);
        let expected_new = snapshot_world(&step["After"]);
        if weekly {
            for (actual, expected) in [(&prior_world, &expected_old), (&next_world, &expected_new)]
            {
                assert!(
                    actual["AdventureAccounts"][&owner]["WeeklyDungeons"]
                        == expected["AdventureAccounts"][&owner]["WeeklyDungeons"],
                    "exact source preference state {name}"
                );
            }
            prior_world["AdventureAccounts"][&owner]["WeeklyDungeons"] =
                next_world["AdventureAccounts"][&owner]["WeeklyDungeons"].clone();
        } else {
            assert!(
                arad_state(&prior_world, &owner) == arad_state(&expected_old, &owner)
                    && arad_state(&next_world, &owner) == arad_state(&expected_new, &owner),
                "exact source preference state {name}"
            );
            prior_world["AdventureAccounts"][&owner]["AradState"] =
                next_world["AdventureAccounts"][&owner]["AradState"].clone();
        }
        assert!(prior_world == next_world, "unrelated account change {name}");
        for key in ["Characters", "Accounts", "Documents"] {
            assert!(before[key] == after[key], "unrelated physical state {name}");
        }
        let source_delta = step["After"]["Revision"].as_i64().unwrap()
            - step["Before"]["Revision"].as_i64().unwrap();
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            source_delta,
            "source preference revision {name}"
        );
        if source_delta == 0 {
            assert!(
                before == after,
                "failed or repeated preference wrote {name}"
            );
        }
        if was_closed {
            assert!(step["Fault"] == true);
        }
        compared += 1;
        proof.push(json!({"Name":name,"FramesCompared":true,"FrameCount":actual.len(),"Before":before,"After":after,"Success":step["Success"]}));
    }
    assert_eq!((compared, peer_notices), (expected_cases, expected_notices));
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::write(
        std::env::var("RUST_ARAD_DUAL_PREFS_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Compared":compared,"PeerNotices":peer_notices,"SkillScope":skill_scope,"Cases":proof})).unwrap(),
    )
    .unwrap();
    if weekly {
        println!(
            "NATIVE_ARAD_DUAL_WEEKLY_PASS cases={compared} peer-notices={peer_notices} warm-source=true no-reward=true"
        );
    } else {
        println!(
            "NATIVE_ARAD_DUAL_PREFS_PASS cases={compared} peer-notices={peer_notices} skill-source={skill_scope} warm-source=true no-reward=true"
        );
    }
}
