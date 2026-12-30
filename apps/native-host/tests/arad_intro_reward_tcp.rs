use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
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

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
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

fn arad_barrier(client: &mut Client, opcode: u16, body: &[u8], notices: usize) -> Vec<Vec<u8>> {
    client.send(opcode, body);
    client.send(469, &[]);
    let mut frames = Vec::new();
    let mut seen = 0;
    for _ in 0..500 {
        let f = client.frame();
        let hit = f[0] == 0 && op(&f) == 402;
        frames.push(f);
        if hit {
            seen += 1;
            if seen == notices {
                return frames;
            }
        }
    }
    panic!("ordinary Arad barrier missing");
}

fn arad_connect(
    auth_address: SocketAddr,
    address: SocketAddr,
    owner: &str,
    login: &Value,
) -> Client {
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    let body =
        serde_json::to_vec(&json!({"account":owner,"password":&password,"mac":&mac})).unwrap();
    let reply = http_login(auth_address, &body);
    assert_eq!(reply, decode(&login["Response"]));
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(c.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    c.send(585, &report);
    c.send(8, &[]);
    let mut seen = false;
    for _ in 0..30 {
        let f = c.frame();
        if f[..3] == [0, 2, 0] {
            seen = true;
        }
        if f[..3] == [0, 231, 6] {
            break;
        }
    }
    assert!(seen);
    let mut mid = (owner.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(owner.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 526]);
    c.send(1, &mid);
    let f = c.frame();
    assert_eq!(&f[..3], &[1, 1, 0]);
    assert_eq!(f[16], 1);
    c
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

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn compare_list(frames: &[Vec<u8>], want: &Value, name: &str) {
    let wanted = want.as_array().unwrap();
    assert_eq!(
        frames.len(),
        wanted.len(),
        "{name} actual {:?} expected {:?}",
        frames.iter().map(|f| op(f)).collect::<Vec<_>>(),
        wanted.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    for (f, w) in frames.iter().zip(wanted) {
        compare_frame(f, w);
    }
}
fn encode(frames: &[Vec<u8>]) -> Vec<String> {
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}

#[test]
#[ignore = "actual C# and Rust ordinary warm Arad introduction edit; Actions only"]
fn source_arad_intro_reward() {
    eprintln!("ARAD_INTRO_STAGE:fixture-load");
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_INTRO_REWARD_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let expected_source = match std::env::var("ARAD_INTRO_SOURCE_MODE") {
        Err(std::env::VarError::NotPresent) => "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
        Ok(mode) if mode == "fd72" => "fd72e69992bcdf9cf46257469944832420df8a28",
        _ => panic!("unsupported Arad intro source mode"),
    };
    assert_eq!(source["SourceCommit"], expected_source);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    eprintln!("ARAD_INTRO_STAGE:fixture-pin");
    let database = std::env::var("RUST_ARAD_INTRO_REWARD_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_intro_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &db_user,
            password.clone(),
        )
        .unwrap()
    };
    eprintln!("ARAD_INTRO_STAGE:schema-init");
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    drop(store);
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(db_user.clone()))
            .pass(Some(password.clone())),
    )
    .unwrap();
    eprintln!("ARAD_INTRO_STAGE:physical-seed");
    seed(&mut sql, &source);
    let entries = source["Entries"].as_array().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    eprintln!("ARAD_INTRO_STAGE:source-owner");
    let owner = source["Owner"].as_str().unwrap();
    assert_eq!(owner, std::env::var("CN100_TEST_GAME_OWNER").unwrap());
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let mut evidence = Vec::new();
    for (label, start, end) in [("fault", 0, 1), ("first", 1, 7), ("fresh", 7, 9)] {
        // The three labels are local fixed literals, never fixture content.
        eprintln!("ARAD_INTRO_STAGE:entry-{label}");
        eprintln!("ARAD_INTRO_STAGE:owner-store-read");
        let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
        let login = entries.iter().find(|e| e["Label"] == label).unwrap();
        let entered = entries
            .iter()
            .find(|e| e["Label"] == format!("{label}-entry"))
            .unwrap();
        clock
            .0
            .store(login["Now"].as_u64().unwrap(), Ordering::SeqCst);
        eprintln!("ARAD_INTRO_STAGE:owner-listeners");
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_addr = auth_listener.local_addr().unwrap();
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
        eprintln!("ARAD_INTRO_STAGE:actual-owner-login");
        let mut client = arad_connect(auth_addr, address, owner, login);
        clock
            .0
            .store(entered["Now"].as_u64().unwrap(), Ordering::SeqCst);
        eprintln!("ARAD_INTRO_STAGE:actual-role-selection");
        let selection = arad_barrier(&mut client, 4, &[0, 0], 2);
        assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        assert!(selection.iter().any(|f| f[..3] == [0, 227, 6]));
        eprintln!("ARAD_INTRO_STAGE:actual-ready");
        arad_barrier(&mut client, 1715, &[0; 16], 1);
        if label == "first" {
            eprintln!("ARAD_INTRO_STAGE:actual-overview");
            arad_barrier(&mut client, 1395, &0u16.to_le_bytes(), 1);
        }
        let mut closed = false;
        for case in &cases[start..end] {
            let name = case["Label"].as_str().unwrap();
            // Fixed allowlisted names only. Raw fixture values remain private.
            let marker = match name {
                "save-fault" => "save-fault",
                "bad-intro-length" => "bad-intro-length",
                "bad-login-length" => "bad-login-length",
                "intro-first" => "intro-first",
                "intro-repeat" => "intro-repeat",
                "login-first" => "login-first",
                "login-repeat" => "login-repeat",
                "fresh-intro-repeat" => "fresh-intro-repeat",
                "fresh-login-repeat" => "fresh-login-repeat",
                _ => "unknown-label",
            };
            eprintln!("ARAD_INTRO_STAGE:case-{marker}");
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            assert!(matches!(opcode, 1800 | 1805));
            clock
                .0
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            eprintln!("ARAD_INTRO_STAGE:case-before-world");
            let before = snapshot(&mut sql);
            let old_world: Value =
                serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
            let source_world: Value =
                serde_json::from_str(case["Before"]["Globals"].as_str().unwrap()).unwrap();
            assert_eq!(old_world, source_world, "original warm world {name}");
            eprintln!("ARAD_INTRO_STAGE:case-command");
            let actual = if case["Fault"] == true {
                sql.query_drop("CREATE TRIGGER arad_intro_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='arad introduction fixture save failure'").unwrap();
                client.send(opcode, &decode(&case["Body"]));
                client.send(469, &[]);
                let mut frames = Vec::new();
                for _ in 0..500 {
                    match client.try_frame() {
                        Ok(f) if f[0] == 0 && op(&f) == 402 => break,
                        Ok(f) => frames.push(f),
                        Err(error)
                            if matches!(
                                error.kind(),
                                io::ErrorKind::UnexpectedEof
                                    | io::ErrorKind::ConnectionReset
                                    | io::ErrorKind::ConnectionAborted
                            ) =>
                        {
                            closed = true;
                            break;
                        }
                        Err(error) => panic!("Arad fault connection {error}"),
                    }
                }
                sql.query_drop("DROP TRIGGER arad_intro_fault").unwrap();
                assert_eq!(closed, case["Closed"].as_bool().unwrap());
                frames
            } else {
                let mut frames = arad_barrier(&mut client, opcode, &decode(&case["Body"]), 1);
                let barrier = frames.pop().unwrap();
                assert_eq!(&barrier[..3], &[0, 146, 1]);
                frames
            };
            eprintln!("warm Arad introduction case {name}");
            eprintln!("ARAD_INTRO_STAGE:case-frame-compare");
            compare_list(&actual, &case["Frames"], name);
            eprintln!("ARAD_INTRO_STAGE:case-after-world");
            let after = snapshot(&mut sql);
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                case["After"]["Revision"].as_i64().unwrap()
                    - case["Before"]["Revision"].as_i64().unwrap()
            );
            let new_world: Value =
                serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
            let expected: Value =
                serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
            assert_eq!(
                new_world, expected,
                "actual account introduction world {name}"
            );
            eprintln!("ARAD_INTRO_STAGE:case-unrelated-rows");
            for field in ["Characters", "Accounts", "Documents"] {
                assert_eq!(
                    before[field], after[field],
                    "unrelated physical {field} {name}"
                );
            }
            evidence
                .push(json!({"Label":name,"Frames":encode(&actual),"Before":before,"After":after}));
        }
        eprintln!("ARAD_INTRO_STAGE:actual-owner-exit");
        if !closed {
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
        }
        drop(client);
        drop(game);
        drop(auth);
    }
    eprintln!("ARAD_INTRO_STAGE:evidence-count");
    assert_eq!(evidence.len(), 9);
    eprintln!("ARAD_INTRO_STAGE:evidence-write");
    std::fs::write(std::env::var("RUST_ARAD_INTRO_REWARD_EVIDENCE").unwrap(),serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":evidence})).unwrap()).unwrap();
    eprintln!("ARAD_INTRO_STAGE:complete");
    println!("NATIVE_ARAD_INTRO_REWARD_PASS cases=9 ordinary-warm=true fresh-relogin=true");
}

// The complete #478 service test emits this private receipt only after
// two genuine paid recruits (one duplicate) and its actual first-use and
// milestone SQL checks. No positive capsule or other asset is invented by
// this route proof. Compare the exact first service response in the same
// original current-owner context through the real C1802 native dispatcher.
#[test]
#[ignore = "actual native same-owner Arad capsule route from real paid duplicate receipt; isolated MySQL"]
fn source_arad_upgrade_route() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_INTRO_REWARD_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let receipt: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("RUST_ARAD_UPGRADE_ROUTE_EVIDENCE").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["SourceCommit"], source["SourceCommit"]);
    assert_eq!(receipt["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(receipt["RustCommit"], source["RustCommit"]);
    assert_eq!(receipt["Complete"], true);
    assert_eq!(source["Complete"], true);
    let owner = source["Owner"].as_str().unwrap();
    assert_eq!(receipt["Owner"], owner);
    assert_eq!(owner, std::env::var("CN100_TEST_GAME_OWNER").unwrap());
    let intro_case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == "intro-first")
        .unwrap();
    assert_eq!(receipt["Now"], intro_case["Now"]);
    let request: Vec<u8> = serde_json::from_value(receipt["Body"].clone()).unwrap();
    assert_eq!(request.len(), 13);
    assert_eq!(request[0], 0);
    assert_eq!(&request[1..5], &0u32.to_le_bytes());
    assert_ne!(&request[5..9], &0u32.to_le_bytes());
    assert_eq!(&request[9..13], &1u32.to_le_bytes());
    let world =
        |snap: &Value| serde_json::from_str::<Value>(snap["Globals"].as_str().unwrap()).unwrap();
    let before_receipt = world(&receipt["Before"]);
    let after_receipt = world(&receipt["After"]);
    let before_data = &before_receipt["AdventureAccounts"][owner];
    let after_data = &after_receipt["AdventureAccounts"][owner];
    // The exact paid duplicate has eight remaining intro tickets, one
    // grade-one mercenary and one capsule. The proven direct service
    // consumes only that capsule without a new ticket or milestone award.
    assert_eq!(before_data["Materials"]["Ticket"], 8);
    assert_eq!(after_data["Materials"], before_data["Materials"]);
    assert_eq!(after_data["Coins"], before_data["Coins"]);
    let before_arad = dof100_native_host::arad_state::AradAccountState::read_native(
        before_data["AradState"].as_str(),
    )
    .unwrap();
    let after_arad = dof100_native_host::arad_state::AradAccountState::read_native(
        after_data["AradState"].as_str(),
    )
    .unwrap();
    assert!(before_arad.tutorial_gift && before_arad.recruited);
    assert_eq!(before_arad.roster.capsules, 1);
    assert_eq!(after_arad.roster.capsules, 0);
    assert_eq!(before_arad.roster.mercenaries.len(), 1);
    assert_eq!(after_arad.roster.mercenaries.len(), 1);
    let old_unit = &before_arad.roster.mercenaries[0];
    let new_unit = &after_arad.roster.mercenaries[0];
    assert_eq!(
        old_unit.id,
        i32::try_from(u32::from_le_bytes(request[5..9].try_into().unwrap())).unwrap()
    );
    assert_eq!(new_unit.id, old_unit.id);
    assert_eq!(
        (old_unit.grade, old_unit.exp, old_unit.reward_level),
        (1, 0, 0)
    );
    assert_eq!(
        (new_unit.grade, new_unit.exp, new_unit.reward_level),
        (1, 50_000, 0)
    );
    assert_eq!(
        receipt["After"]["Revision"].as_i64().unwrap()
            - receipt["Before"]["Revision"].as_i64().unwrap(),
        1
    );
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(receipt["Before"][field], receipt["After"][field]);
    }
    let expected = receipt["Packets"].as_array().unwrap();
    assert_eq!(
        expected
            .iter()
            .map(|p| (p["Class"].as_u64().unwrap(), p["Opcode"].as_u64().unwrap()))
            .collect::<Vec<_>>(),
        vec![(0, 1880), (0, 1882), (0, 1883), (1, 1802)]
    );
    assert_eq!(expected[3]["Body"], json!([1]));

    let database = std::env::var("RUST_ARAD_UPGRADE_ROUTE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_upgrade_route_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &db_user,
            password.clone(),
        )
        .unwrap()
    };
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    drop(store);
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(db_user.clone()))
            .pass(Some(password.clone())),
    )
    .unwrap();
    // Exact generated actual service receipt, no row edits or asset grants.
    seed(&mut sql, &json!({"Initial":&receipt["Before"]}));
    let now = receipt["Now"].as_u64().unwrap();
    let login = source["Entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["Label"] == "first")
        .unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(login["Now"].as_u64().unwrap())));
    let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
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
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:login");
    let mut client = arad_connect(auth_address, address, owner, login);
    // Login uses its exact original recorded timestamp; the selected
    // command and warm cache use the recorded paid service timestamp.
    clock.0.store(now, Ordering::SeqCst);
    let selection = arad_barrier(&mut client, 4, &[0, 0], 2);
    assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    arad_barrier(&mut client, 1715, &[0; 16], 1);
    arad_barrier(&mut client, 1395, &0u16.to_le_bytes(), 1);
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:warm-owner");
    let before = snapshot(&mut sql);
    assert_eq!(world(&before), before_receipt);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(before[field], receipt["Before"][field]);
    }
    let dispatch = |client: &mut Client, body: &[u8]| {
        let mut frames = arad_barrier(client, 1802, body, 1);
        let barrier = frames.pop().unwrap();
        assert_eq!(barrier[..3], [0, 146, 1]);
        frames
    };
    let denied = |frames: &[Vec<u8>]| {
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0][0], op(&frames[0])), (1, 1802));
        assert_eq!(&frames[0][16..], &[0, 1, 0]);
    };
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:bad-length");
    denied(&dispatch(&mut client, &request[..12]));
    assert_eq!(snapshot(&mut sql), before);
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:actual-command");
    let actual = dispatch(&mut client, &request);
    assert_eq!(actual.len(), expected.len());
    for (frame, packet) in actual.iter().zip(expected) {
        assert_eq!(u64::from(frame[0]), packet["Class"].as_u64().unwrap());
        assert_eq!(u64::from(op(frame)), packet["Opcode"].as_u64().unwrap());
        assert_eq!(frame[15] != 0, packet["Compressed"].as_bool().unwrap());
        assert!(!packet["Compressed"].as_bool().unwrap());
        let bytes: Vec<u8> = serde_json::from_value(packet["Body"].clone()).unwrap();
        assert_eq!(&frame[16..], bytes);
    }
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:actual-world");
    let after = snapshot(&mut sql);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        1
    );
    assert_eq!(world(&after), after_receipt);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(before[field], after[field]);
    }
    eprintln!("ARAD_UPGRADE_ROUTE_STAGE:replay");
    denied(&dispatch(&mut client, &request));
    assert_eq!(snapshot(&mut sql), after);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_ARAD_UPGRADE_ROUTE_PASS paid_duplicate=1 command=13 responses=4 writes=1 rejected=2"
    );
}

// The original Random.Shared and native trusted random source are separate.
// Exercise one actual ordinary paid route with genuine intro-earned tickets,
// and check the source-defined legal result and committed packet projections
// rather than requiring an identical unrelated random draw.
#[test]
#[ignore = "actual native ordinary C1801 route from genuine intro tickets; isolated MySQL/TCP"]
fn source_arad_recruit_route() {
    source_arad_earned_route(false);
}

#[test]
#[ignore = "actual native current-owner preset of genuinely paid recruit; dedicated isolated MySQL/TCP"]
fn source_arad_mercenary_preset_route() {
    source_arad_earned_route(true);
}

fn source_arad_earned_route(preset_mode: bool) {
    use dof100_native_host::{
        adventure::NativeAdventureProfile,
        adventure_session::AdventureProgress,
        arad_catalog::AradCatalog,
        arad_packets::AradOverview,
        arad_state::{AradAccountState, AradUnit},
    };
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_INTRO_REWARD_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let native: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("RUST_ARAD_INTRO_REWARD_EVIDENCE").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(native["SourceCommit"], source["SourceCommit"]);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(native["RustCommit"], source["RustCommit"]);
    assert_eq!(source["Complete"], true);
    assert_eq!(native["Complete"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 9);
    assert_eq!(native["Cases"].as_array().unwrap().len(), 9);
    let owner = source["Owner"].as_str().unwrap();
    assert_eq!(owner, std::env::var("CN100_TEST_GAME_OWNER").unwrap());
    let intro = |data: &Value| {
        data["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["Label"] == "intro-first")
            .unwrap()
            .clone()
    };
    let source_case = intro(&source);
    let native_case = intro(&native);
    let world =
        |snap: &Value| serde_json::from_str::<Value>(snap["Globals"].as_str().unwrap()).unwrap();
    let old_world = world(&native_case["Before"]);
    let paid_world = world(&native_case["After"]);
    assert_eq!(old_world, world(&source_case["Before"]));
    assert_eq!(paid_world, world(&source_case["After"]));
    let old = &old_world["AdventureAccounts"][owner];
    let paid = &paid_world["AdventureAccounts"][owner];
    assert_eq!(old["Materials"]["Ticket"], 0);
    assert_eq!(paid["Materials"]["Ticket"], 10);
    assert_eq!(paid["Materials"]["EventTicket"], 0);
    assert_eq!(paid["Materials"]["SpecialTicket"], 0);
    assert!(
        !AradAccountState::read_native(old["AradState"].as_str())
            .unwrap()
            .tutorial_gift
    );
    let original_arad = AradAccountState::read_native(paid["AradState"].as_str()).unwrap();
    assert!(original_arad.tutorial_gift && !original_arad.recruited);
    assert!(original_arad.roster.mercenaries.is_empty());
    assert_eq!(original_arad.roster.capsules, 0);
    assert_eq!(original_arad.roster.next_id, 1);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(native_case["Before"][field], native_case["After"][field]);
    }
    assert_eq!(
        native_case["After"]["Revision"].as_i64().unwrap()
            - native_case["Before"]["Revision"].as_i64().unwrap(),
        source_case["After"]["Revision"].as_i64().unwrap()
            - source_case["Before"]["Revision"].as_i64().unwrap()
    );
    let (database_env, database_prefix) = if preset_mode {
        (
            "RUST_ARAD_MERCENARY_PRESET_DATABASE",
            "dnf100_arad_mercenary_preset_rust_",
        )
    } else {
        (
            "RUST_ARAD_RECRUIT_ROUTE_DATABASE",
            "dnf100_arad_recruit_route_rust_",
        )
    };
    let database = std::env::var(database_env).unwrap();
    assert!(
        database
            .strip_prefix(database_prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &db_user,
            password.clone(),
        )
        .unwrap()
    };
    drop(NativeMysqlStore::initialize_empty(config()).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(db_user.clone()))
            .pass(Some(password.clone())),
    )
    .unwrap();
    // No edited role, wallet, roster or reward counter. Replay the complete,
    // verified native post-intro snapshot and use normal current-owner entry.
    seed(&mut sql, &json!({"Initial":&native_case["After"]}));
    let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let initial = store.account_snapshot(owner).unwrap();
    let role = initial.characters.iter().find(|r| r.slot == 0).unwrap();
    assert_eq!(role.account_id, owner);
    let role_id = role.id;
    let now = source_case["Now"].as_u64().unwrap();
    let seconds = i64::try_from(now / 1000).unwrap();
    let entry = |label: &str| {
        source["Entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["Label"] == label)
            .unwrap()
    };
    let clock = Arc::new(Clock(AtomicU64::new(
        entry("first")["Now"].as_u64().unwrap(),
    )));
    let open = || {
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
        (auth, auth_address, game, address)
    };
    let select_and_overview = |client: &mut Client| {
        let selection = arad_barrier(client, 4, &[0, 0], 2);
        assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        arad_barrier(client, 1715, &[0; 16], 1);
        arad_barrier(client, 1395, &0u16.to_le_bytes(), 1)
    };
    let dispatch = |client: &mut Client, body: &[u8]| {
        let mut frames = arad_barrier(client, 1801, body, 1);
        assert_eq!(frames.pop().unwrap()[..3], [0, 146, 1]);
        frames
    };
    let denied = |frames: &[Vec<u8>]| {
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0][0], op(&frames[0])), (1, 1801));
        assert_eq!(&frames[0][16..], &[0, 1, 0]);
    };
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:login");
    let (auth, auth_address, game, address) = open();
    let mut client = arad_connect(auth_address, address, owner, entry("first"));
    clock.0.store(now, Ordering::SeqCst);
    let _ = select_and_overview(&mut client);
    let before = snapshot(&mut sql);
    assert_eq!(world(&before), paid_world);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(before[field], native_case["After"][field]);
    }
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:bad-length");
    denied(&dispatch(&mut client, &[0; 3]));
    denied(&dispatch(&mut client, &[0; 5]));
    assert_eq!(snapshot(&mut sql), before);
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:actual-command");
    let frames = dispatch(&mut client, &[0; 4]);
    let after = snapshot(&mut sql);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        1
    );
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(before[field], after[field]);
    }
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:actual-world");
    let after_world = world(&after);
    let next = &after_world["AdventureAccounts"][owner];
    let actual_arad = AradAccountState::read_native(next["AradState"].as_str()).unwrap();
    assert_eq!(actual_arad.roster.mercenaries.len(), 1);
    let unit = &actual_arad.roster.mercenaries[0];
    let catalog = AradCatalog::pinned().unwrap();
    assert!((1..=4).contains(&unit.grade));
    assert!(catalog.template(unit).is_some());
    assert_eq!(
        *unit,
        AradUnit {
            id: 1,
            grade: unit.grade,
            job: unit.job,
            grow: unit.grow,
            ..AradUnit::default()
        }
    );
    let mut expected_arad = original_arad;
    expected_arad.recruited = true;
    expected_arad.roster.mercenaries.push(unit.clone());
    expected_arad.roster.next_id = 2;
    assert_eq!(actual_arad, expected_arad);
    // Fixed original challenge rules: grade1 increments 108; grade2's 109
    // requires completed 108; first grade3 increments 110/111/112; grade4
    // is not counted. No claim or completion can occur on this first draw.
    let changed_ids: &[&str] = match unit.grade {
        1 => &["108"],
        3 => &["110", "111", "112"],
        _ => &[],
    };
    let mut expected_world = paid_world.clone();
    let expected = &mut expected_world["AdventureAccounts"][owner];
    expected["Materials"]["Ticket"] = json!(9);
    expected["AradState"] = json!(expected_arad.write_native().unwrap());
    if !changed_ids.is_empty() {
        let old_ledger = paid["ChallengeState"].as_str().unwrap();
        let mut ledger: Value = serde_json::from_str(old_ledger).unwrap();
        for key in changed_ids {
            assert!(ledger["Finished"][*key].is_null());
            assert!(ledger["Counts"][*key].is_null() || ledger["Counts"][*key] == 0);
            assert!(ledger["Distinct"][*key].is_null() || ledger["Distinct"][*key] == json!([]));
            ledger["Counts"][*key] = json!(1);
            ledger["Distinct"][*key] = json!([unit.job * 16 + unit.grow]);
        }
        let actual_ledger: Value =
            serde_json::from_str(next["ChallengeState"].as_str().unwrap()).unwrap();
        assert_eq!(actual_ledger, ledger);
        expected["ChallengeState"] = next["ChallengeState"].clone();
    }
    assert_eq!(after_world, expected_world);
    // Actual notifications from the committed same-owner row. The random
    // outcome is checked against source shape and persisted state, never
    // compared byte-for-byte against an independently sampled C# outcome.
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:actual-packets");
    let snapshot_after = store.account_snapshot(owner).unwrap();
    assert_eq!(snapshot_after.globals, after_world);
    let progress = AdventureProgress::read(&snapshot_after, seconds).unwrap();
    let overview = AradOverview {
        state: &actual_arad,
        characters: &snapshot_after.characters,
        team_level: i32::from(progress.level),
        team_coins: progress.coins,
        today: dof100_native_host::journey::service_day(seconds).unwrap(),
        region: 0,
    };
    let members = overview.members(catalog, false, false).unwrap();
    let status = overview.status();
    let mut ack = vec![1];
    ack.extend(1u32.to_le_bytes());
    for value in [unit.id, unit.grade - 1, unit.job, unit.grow] {
        ack.extend((value as u32).to_le_bytes());
    }
    ack.push(0);
    assert_eq!(frames.len(), changed_ids.len() + 5);
    let challenge_body = dof100_native_host::challenges::ChallengeCatalog::pinned()
        .unwrap()
        .notification1763(next, false)
        .unwrap();
    let mut challenge_rows = Vec::new();
    assert_eq!(challenge_body[0], 5);
    let mut at = 1;
    for tab in 1..5 {
        assert_eq!(challenge_body[at], tab);
        let count = u16::from_le_bytes(challenge_body[at + 1..at + 3].try_into().unwrap());
        at += 3;
        for _ in 0..count {
            challenge_rows.push((tab, &challenge_body[at..at + 7]));
            at += 7;
        }
    }
    let challenge_tail = &challenge_body[at..challenge_body.len() - 4];
    for (frame, id) in frames.iter().zip(changed_ids) {
        assert_eq!((frame[0], op(frame)), (0, 1765));
        assert_eq!(
            i16::from_le_bytes(frame[17..19].try_into().unwrap()).to_string(),
            *id
        );
        assert_eq!(i32::from_le_bytes(frame[19..23].try_into().unwrap()), 1);
        assert_eq!(frame[23], 0);
        assert_eq!(frame[15], 0);
        let (tab, row) = challenge_rows
            .iter()
            .find(|(_, row)| i16::from_le_bytes(row[..2].try_into().unwrap()).to_string() == *id)
            .unwrap();
        let mut body = vec![*tab];
        body.extend_from_slice(row);
        body.extend_from_slice(challenge_tail);
        assert_eq!(&frame[16..], body);
    }
    let inventory = dof100_native_host::inventory::arad_inventory_body(&next["Materials"]).unwrap();
    let profile = NativeAdventureProfile::from_snapshot(&snapshot_after, seconds).unwrap();
    let profile_body = profile.info_body(role_id, false).unwrap();
    for (frame, (class, opcode, expected)) in frames[changed_ids.len()..].iter().zip([
        (0, 13, &inventory),
        (0, 1331, &profile_body),
        (0, 1882, &members),
        (0, 1883, &status),
        (1, 1801, &ack),
    ]) {
        assert_eq!((frame[0], op(frame)), (class, opcode));
        assert_eq!(frame[15], 0);
        assert_eq!(&frame[16..], expected);
    }
    // A malformed repeat is not a free draw. A second valid kind-0 request
    // with another real ticket is allowed in source and is not labelled a
    // failed replay here; its service payment already has a separate proof.
    denied(&dispatch(&mut client, &[0; 3]));
    assert_eq!(snapshot(&mut sql), after);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    eprintln!("ARAD_RECRUIT_ROUTE_STAGE:fresh-reselect");
    clock
        .0
        .store(entry("fresh")["Now"].as_u64().unwrap(), Ordering::SeqCst);
    let (auth, auth_address, game, address) = open();
    let mut client = arad_connect(auth_address, address, owner, entry("fresh"));
    clock.0.store(
        entry("fresh-entry")["Now"].as_u64().unwrap(),
        Ordering::SeqCst,
    );
    let fresh_frames = select_and_overview(&mut client);
    assert!(
        fresh_frames
            .iter()
            .any(|f| (f[0], op(f)) == (0, 1882) && &f[16..] == members.as_slice())
    );
    assert!(
        fresh_frames
            .iter()
            .any(|f| (f[0], op(f)) == (0, 1883) && &f[16..] == status.as_slice())
    );
    let fresh = snapshot(&mut sql);
    assert_eq!(world(&fresh)["AdventureAccounts"][owner], *next);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(fresh[field], after[field]);
    }
    denied(&dispatch(&mut client, &[0; 3]));
    assert_eq!(snapshot(&mut sql), fresh);
    if preset_mode {
        // #499 has just independently earned and verified the selected
        // owner's actual mercenary. Original C# does the same with its own
        // independent random draw. The preset packets contain only owned
        // member IDs/slots/names, not the sampled grade or specialization.
        let proof = &source["MercenaryPreset"];
        assert_eq!(proof["Complete"], true);
        let source_unit = AradUnit {
            id: i32::try_from(proof["Mercenary"].as_u64().unwrap()).unwrap(),
            grade: i32::try_from(proof["Grade"].as_i64().unwrap()).unwrap(),
            job: i32::try_from(proof["Job"].as_i64().unwrap()).unwrap(),
            grow: i32::try_from(proof["Grow"].as_i64().unwrap()).unwrap(),
            ..AradUnit::default()
        };
        assert!((1..=4).contains(&source_unit.grade));
        assert!(catalog.template(&source_unit).is_some());
        // Both first IDs derive from genuine original empty roster NextId=1,
        // never a separately supplied member, but the grades/jobs may differ.
        assert_eq!(unit.id, source_unit.id);
        let mercenary = u32::try_from(unit.id).unwrap();
        let hero = u32::from(initial.characters.iter().find(|r| r.slot == 1).unwrap().id);
        let cases = proof["Cases"].as_array().unwrap();
        assert!(cases.iter().map(|c| c["Label"].as_str().unwrap()).eq([
            "rename",
            "save",
            "duplicate",
            "ambiguous",
            "apply",
            "repeat",
            "fresh-repeat"
        ]));
        let context = EarnedPresetContext {
            owner,
            mercenary,
            hero,
            original: unit,
            clock: &clock,
        };
        for case in &cases[..6] {
            check_earned_preset_case(&mut client, &mut sql, &context, case);
        }
        let before_reselect = snapshot(&mut sql);
        client.send(3, &[0]);
        assert_eq!(client.frame()[..3], [1, 3, 0]);
        drop(client);
        drop(game);
        drop(auth);
        eprintln!("ARAD_EARNED_PRESET_STAGE:fresh-reselect");
        clock.0.store(
            entry("preset-fresh")["Now"].as_u64().unwrap(),
            Ordering::SeqCst,
        );
        let (auth, auth_address, game, address) = open();
        let mut client = arad_connect(auth_address, address, owner, entry("preset-fresh"));
        clock.0.store(
            entry("preset-fresh-entry")["Now"].as_u64().unwrap(),
            Ordering::SeqCst,
        );
        let fresh = select_and_overview(&mut client);
        let source_frame = &cases[5]["Frames"][0];
        let preset_frame = fresh.iter().find(|f| (f[0], op(f)) == (0, 1879)).unwrap();
        compare_frame(preset_frame, source_frame);
        assert!(
            fresh
                .iter()
                .any(|f| (f[0], op(f)) == (0, 1882) && &f[16..] == members.as_slice())
        );
        let reselected = snapshot(&mut sql);
        assert_eq!(
            world(&reselected)["AdventureAccounts"][owner],
            world(&before_reselect)["AdventureAccounts"][owner]
        );
        for field in ["Accounts", "Characters", "Documents"] {
            assert_eq!(reselected[field], before_reselect[field]);
        }
        check_earned_preset_case(&mut client, &mut sql, &context, &cases[6]);
        assert_eq!(snapshot(&mut sql), reselected);
        client.send(3, &[0]);
        assert_eq!(client.frame()[..3], [1, 3, 0]);
        drop(client);
        drop(game);
        drop(auth);
        println!(
            "NATIVE_EARNED_MERCENARY_PRESET_PASS paid=1 cases=7 writes=3 rejected=2 repeated=2 fresh-reselect=true"
        );
    } else {
        client.send(3, &[0]);
        assert_eq!(client.frame()[..3], [1, 3, 0]);
        drop(client);
        drop(game);
        drop(auth);
        println!(
            "NATIVE_ARAD_RECRUIT_ROUTE_PASS paid=1 ticket=10-to-9 writes=1 rejected=4 legal-random=true fresh-reselect=true"
        );
    }
}

struct EarnedPresetContext<'a> {
    owner: &'a str,
    mercenary: u32,
    hero: u32,
    original: &'a dof100_native_host::arad_state::AradUnit,
    clock: &'a Clock,
}

fn check_earned_preset_case(
    client: &mut Client,
    sql: &mut Conn,
    context: &EarnedPresetContext<'_>,
    case: &Value,
) {
    use dof100_native_host::arad_state::{AradAccountState, AradPreset, AradSeat};
    let label = case["Label"].as_str().unwrap();
    let (opcode, index, success, writes) = match label {
        "rename" => (1799, 1, true, 1),
        "save" => (1798, 1, true, 1),
        "duplicate" | "ambiguous" => (1798, 1, false, 0),
        "apply" => (1798, 0, true, 1),
        "repeat" | "fresh-repeat" => (1798, 0, true, 0),
        _ => panic!("unexpected earned mercenary case"),
    };
    // All output tags are allowlisted labels from the match above, not raw
    // source data. Keep the complete evidence private on the isolated run.
    eprintln!("ARAD_EARNED_PRESET_STAGE:{label}");
    assert_eq!(case["Opcode"], opcode);
    assert_eq!(case["Success"], success);
    assert_eq!(case["Writes"], writes);
    let name = "merc-team";
    let body = if opcode == 1799 {
        let mut body = (index as u32).to_le_bytes().to_vec();
        body.extend((name.len() as u32).to_le_bytes());
        body.extend(name.as_bytes());
        body
    } else {
        let mut body = vec![0; 73];
        body[..4].copy_from_slice(&(index as u32).to_le_bytes());
        body[25..29].copy_from_slice(&context.mercenary.to_le_bytes());
        if label == "duplicate" {
            body[37..41].copy_from_slice(&context.mercenary.to_le_bytes());
        }
        if label == "ambiguous" {
            body[33..37].copy_from_slice(&context.hero.to_le_bytes());
        }
        body
    };
    assert_eq!(body, decode(&case["Body"]));
    context
        .clock
        .0
        .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
    let before = snapshot(sql);
    let world =
        |snap: &Value| serde_json::from_str::<Value>(snap["Globals"].as_str().unwrap()).unwrap();
    let mut expected_world = world(&before);
    let account = &mut expected_world["AdventureAccounts"][context.owner];
    let mut state = AradAccountState::read_native(account["AradState"].as_str()).unwrap();
    assert_eq!(account["Materials"]["Ticket"], 9);
    assert_eq!(
        state.roster.mercenaries.as_slice(),
        std::slice::from_ref(context.original)
    );
    if success {
        let mut seats = vec![AradSeat::default(); 4];
        if opcode == 1798 {
            seats[0].mercenary = context.mercenary;
        }
        let expected_name = if index == 0 {
            state
                .current
                .as_ref()
                .map_or_else(String::new, |p| p.name.clone())
        } else {
            name.to_owned()
        };
        let expected = AradPreset {
            index: index as u32,
            name: expected_name,
            seats,
            ..AradPreset::default()
        };
        assert_eq!(
            expected,
            serde_json::from_value::<AradPreset>(case["Expected"].clone()).unwrap()
        );
        if index == 0 {
            state.current = Some(expected);
        } else if let Some(old) = state
            .roster
            .presets
            .iter_mut()
            .find(|p| p.index == index as u32)
        {
            *old = expected;
        } else {
            state.roster.presets.push(expected);
        }
        account["AradState"] = json!(state.write_native().unwrap());
    } else {
        assert!(case["Expected"].is_null());
    }
    let mut frames = arad_barrier(client, opcode, &body, 1);
    assert_eq!(frames.pop().unwrap()[..3], [0, 146, 1]);
    compare_list(&frames, &case["Frames"], "earned mercenary preset");
    if success {
        assert_eq!(frames.len(), 2);
        assert_eq!((frames[0][0], op(&frames[0])), (0, 1879));
        assert_eq!((frames[1][0], op(&frames[1])), (1, opcode));
        assert_eq!(&frames[1][16..], &[1]);
    } else {
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0][0], op(&frames[0])), (1, opcode));
        assert_eq!(&frames[0][16..], &[0, 1, 0]);
    }
    let after = snapshot(sql);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        i64::from(writes)
    );
    assert_eq!(world(&after), expected_world);
    for field in ["Accounts", "Characters", "Documents"] {
        assert_eq!(after[field], before[field]);
    }
    if writes == 0 {
        assert_eq!(after, before);
    }
}

// Controlled import of the complete real paid duplicate/capsule receipt to
// both runtimes. Original source C1802 and native C1802 are compared on the
// same earned state; the original source did not independently draw those
// particular six duplicates, and no RNG, stock or permission is altered.
#[test]
#[ignore = "actual fd72 source and native owned first milestone from genuine paid duplicate receipt; isolated SQL/TCP"]
fn source_arad_milestone_route() {
    use dof100_native_host::arad_state::AradAccountState;
    let service: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("RUST_ARAD_MILESTONE_ROUTE_EVIDENCE").unwrap()).unwrap(),
    )
    .unwrap();
    let original: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_MILESTONE_ROUTE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        service["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(original["SourceCommit"], service["SourceCommit"]);
    assert_eq!(service["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(original["RustCommit"], service["RustCommit"]);
    assert_eq!(service["Complete"], true);
    assert_eq!(original["Complete"], true);
    assert_eq!(original["ControlledImportedEarnedState"], true);
    assert_eq!(service["PaidDraws"], 7);
    assert_eq!(service["EarnedCapsules"], 6);
    assert_eq!(service["EarlierUsedCapsules"], 1);
    let owner = service["Owner"].as_str().unwrap();
    assert_eq!(original["Owner"], owner);
    assert_eq!(owner, std::env::var("CN100_TEST_GAME_OWNER").unwrap());
    let request: Vec<u8> = serde_json::from_value(service["Body"].clone()).unwrap();
    assert_eq!(request.len(), 13);
    assert_eq!(request[0], 0);
    assert_eq!(&request[1..5], &0u32.to_le_bytes());
    assert_eq!(&request[9..13], &5u32.to_le_bytes());
    let world =
        |snap: &Value| serde_json::from_str::<Value>(snap["Globals"].as_str().unwrap()).unwrap();
    let before_world = world(&service["Before"]);
    let after_world = world(&service["After"]);
    let before_data = &before_world["AdventureAccounts"][owner];
    let after_data = &after_world["AdventureAccounts"][owner];
    let before_arad = AradAccountState::read_native(before_data["AradState"].as_str()).unwrap();
    let after_arad = AradAccountState::read_native(after_data["AradState"].as_str()).unwrap();
    assert!(before_arad.tutorial_gift && before_arad.recruited);
    assert_eq!(before_arad.roster.mercenaries.len(), 1);
    assert_eq!(after_arad.roster.mercenaries.len(), 1);
    assert_eq!(before_arad.roster.capsules, 5);
    assert_eq!(after_arad.roster.capsules, 0);
    let before_unit = &before_arad.roster.mercenaries[0];
    let after_unit = &after_arad.roster.mercenaries[0];
    assert_eq!(
        before_unit.id,
        i32::try_from(u32::from_le_bytes(request[5..9].try_into().unwrap())).unwrap()
    );
    assert_eq!(
        (before_unit.grade, before_unit.exp, before_unit.reward_level),
        (1, 50_000, 0)
    );
    assert_eq!(after_unit.id, before_unit.id);
    assert_eq!(
        (after_unit.grade, after_unit.exp, after_unit.reward_level),
        (1, 300_000, 10)
    );
    assert_eq!(before_data["Materials"]["Ticket"], 3);
    assert_eq!(after_data["Materials"], before_data["Materials"]);
    assert_eq!(
        after_data["Coins"].as_i64().unwrap() - before_data["Coins"].as_i64().unwrap(),
        50
    );
    let same_state = |actual: &Value, expected: &Value| {
        assert_eq!(world(actual), world(expected));
        for field in ["Accounts", "Characters", "Documents"] {
            assert_eq!(actual[field], expected[field]);
        }
    };
    let cases = original["Cases"].as_array().unwrap();
    assert!(cases.iter().map(|c| c["Label"].as_str().unwrap()).eq([
        "bad-length",
        "milestone",
        "replay",
        "fresh-replay"
    ]));
    same_state(&cases[1]["Before"], &service["Before"]);
    same_state(&cases[1]["After"], &service["After"]);
    let packets = service["Packets"].as_array().unwrap();
    let source_frames = cases[1]["Frames"].as_array().unwrap();
    assert_eq!(packets.len(), source_frames.len());
    for (packet, frame) in packets.iter().zip(source_frames) {
        let frame = decode(frame);
        let body: Vec<u8> = serde_json::from_value(packet["Body"].clone()).unwrap();
        assert_eq!(u64::from(frame[0]), packet["Class"].as_u64().unwrap());
        assert_eq!(u64::from(op(&frame)), packet["Opcode"].as_u64().unwrap());
        assert_eq!(packet["Compressed"], false);
        assert_eq!(frame[15], 0);
        assert_eq!(&frame[16..], body);
    }
    let database = std::env::var("RUST_ARAD_MILESTONE_ROUTE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_arad_milestone_route_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &db_user,
            password.clone(),
        )
        .unwrap()
    };
    drop(NativeMysqlStore::initialize_empty(config()).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(db_user.clone()))
            .pass(Some(password.clone())),
    )
    .unwrap();
    seed(&mut sql, &json!({"Initial": &service["Before"]}));
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    for (label, start, end) in [("first", 0, 3), ("fresh", 3, 4)] {
        eprintln!("ARAD_MILESTONE_ROUTE_STAGE:entry-{label}");
        let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
        let login = original["Entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["Label"] == label)
            .unwrap();
        let entered = original["Entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["Label"] == format!("{label}-entry"))
            .unwrap();
        clock
            .0
            .store(login["Now"].as_u64().unwrap(), Ordering::SeqCst);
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
        let mut client = arad_connect(auth_address, address, owner, login);
        clock
            .0
            .store(entered["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let selection = arad_barrier(&mut client, 4, &[0, 0], 2);
        assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        arad_barrier(&mut client, 1715, &[0; 16], 1);
        let overview = arad_barrier(&mut client, 1395, &0u16.to_le_bytes(), 1);
        if label == "fresh" {
            // Both source-confirmed committed member and status are returned
            // by normal owner re-selection, not a detached seeded projection.
            let source_fresh = original["FreshOverview"].as_array().unwrap();
            for opcode in [1880, 1882, 1883] {
                let expected = source_fresh
                    .iter()
                    .find(|f| {
                        let f = decode(f);
                        (f[0], op(&f)) == (0, opcode)
                    })
                    .unwrap();
                let actual = overview
                    .iter()
                    .find(|f| (f[0], op(f)) == (0, opcode))
                    .unwrap();
                compare_frame(actual, expected);
            }
        }
        same_state(&snapshot(&mut sql), &cases[start]["Before"]);
        for case in &cases[start..end] {
            let marker = match case["Label"].as_str().unwrap() {
                "bad-length" => "bad-length",
                "milestone" => "milestone",
                "replay" => "replay",
                "fresh-replay" => "fresh-replay",
                _ => panic!("unexpected milestone case"),
            };
            eprintln!("ARAD_MILESTONE_ROUTE_STAGE:{marker}");
            clock
                .0
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let body = decode(&case["Body"]);
            assert_eq!(
                body,
                if marker == "bad-length" {
                    &request[..12]
                } else {
                    &request[..]
                }
            );
            assert_eq!(case["Success"], marker == "milestone");
            let before = snapshot(&mut sql);
            same_state(&before, &case["Before"]);
            let mut frames = arad_barrier(&mut client, 1802, &body, 1);
            assert_eq!(frames.pop().unwrap()[..3], [0, 146, 1]);
            compare_list(&frames, &case["Frames"], marker);
            let after = snapshot(&mut sql);
            same_state(&after, &case["After"]);
            let writes = after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap();
            assert_eq!(writes, if marker == "milestone" { 1 } else { 0 });
            if marker != "milestone" {
                assert_eq!(after, before);
                assert_eq!(frames.len(), 1);
                assert_eq!((frames[0][0], op(&frames[0])), (1, 1802));
                assert_eq!(&frames[0][16..], &[0, 1, 0]);
            } else {
                let expected_order: Vec<_> = packets
                    .iter()
                    .map(|p| (p["Class"].as_u64().unwrap(), p["Opcode"].as_u64().unwrap()))
                    .collect();
                assert_eq!(
                    frames
                        .iter()
                        .map(|f| (u64::from(f[0]), u64::from(op(f))))
                        .collect::<Vec<_>>(),
                    expected_order
                );
            }
        }
        client.send(3, &[0]);
        assert_eq!(client.frame()[..3], [1, 3, 0]);
        drop(client);
        drop(game);
        drop(auth);
    }
    println!(
        "NATIVE_ARAD_MILESTONE_ROUTE_PASS imported=1 capsules=5 exp=300000 reward=50 writes=1 rejected=3 fresh-reselect=true"
    );
}
