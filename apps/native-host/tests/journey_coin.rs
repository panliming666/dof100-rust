use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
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
    assert_eq!(client.frame()[..3], [1, 1, 0]);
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

fn auction(snapshot: &Value) -> (i64, Value) {
    for doc in snapshot["Documents"].as_array().unwrap() {
        if doc["Key"] == "auction-mailbox" {
            return (
                doc["Revision"].as_i64().unwrap(),
                serde_json::from_str(doc["Raw"].as_str().unwrap()).unwrap(),
            );
        }
    }
    (0, Value::Null)
}
fn festival(snapshot: &Value, account: &str) -> Value {
    for document in snapshot["Documents"].as_array().unwrap() {
        if document["Key"] == "auction-mailbox" {
            let payload: Value = serde_json::from_str(document["Raw"].as_str().unwrap()).unwrap();
            return payload["Festivals"][account].clone();
        }
    }
    Value::Null
}
fn time(snapshot: &Value, account: &str) -> (u64, u64) {
    let value = festival(snapshot, account);
    (
        value["ExploreTime"]["Through"].as_u64().unwrap_or(0),
        value["ExploreTime"]["TotalMs"].as_u64().unwrap_or(0),
    )
}
fn coin(snapshot: &Value, account: &str) -> i64 {
    let globals: Value = serde_json::from_str(snapshot["Globals"].as_str().unwrap()).unwrap();
    globals["AdventureAccounts"][account]["Materials"]["Festival"]["DanjinCoin"]
        .as_i64()
        .unwrap_or(0)
}
fn physical_role(snapshot: &Value, id: u16) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| serde_json::from_str::<CharacterRecord>(raw.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
}
#[test]
#[ignore = "actual pinned C# TCP and native TCP, isolated SQL; Actions only"]
fn source_journey_coin_mail_shared_account() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_COIN_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 16);
    let database = std::env::var("RUST_JOURNEY_COIN_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_coin_rust_")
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
    let schedule = JourneySchedule::from_json(&activity).unwrap();
    assert!(schedule.enabled);
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_JOURNEY_COIN_EVIDENCE").unwrap())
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
    let mut evidence = Vec::new();
    let mut last_at = first_time;
    let mut last_tick = 1_000_000;
    for session in source["Sessions"].as_array().unwrap() {
        let owner = session["Account"].as_str().unwrap();
        let cases: Vec<_> = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Account"] == owner)
            .collect();
        let mut client = connect(auth_address, address, session);
        for (index, case) in cases.iter().enumerate() {
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let before = snapshot(&mut sql);
            let (_, prior_total) = time(&case["Before"], owner);
            let (through, total) = time(&case["After"], owner);
            let now = if opcode == 4 && owner == "tcp_account" {
                let future = cases[index + 1..]
                    .iter()
                    .find(|c| time(&c["After"], owner).1 > total)
                    .expect("source next real time credit");
                let (future_through, future_total) = time(&future["After"], owner);
                future_through - (future_total - total)
            } else if total > prior_total {
                through
            } else {
                case["Now"].as_u64().unwrap().max(last_at)
            };
            last_tick += if total > prior_total {
                total - prior_total
            } else if opcode == 4 {
                now - last_at
            } else {
                0
            };
            clock.0.store(now, Ordering::SeqCst);
            clock.1.store(last_tick, Ordering::SeqCst);
            last_at = now;
            let fault = case["Fault"].as_str().unwrap();
            if fault == "world" {
                sql.query_drop("CREATE TRIGGER coin_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual coin wallet fail'").unwrap();
            } else if fault == "header" {
                sql.query_drop("CREATE TRIGGER coin_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual coin header fail'").unwrap();
            }
            let frames = client.exchange(opcode, &decode(&case["Body"]));
            if !fault.is_empty() {
                sql.query_drop("DROP TRIGGER coin_fault").unwrap();
            }
            let actual: Vec<_> = frames
                .iter()
                .filter(|f| match opcode {
                    4 => {
                        f[0] == 0 && op(f) == 13 && f[16] == 44
                            || matches!(op(f), 1331 | 1292 | 1785 | 108)
                    }
                    7 => op(f) == 108,
                    95 | 96 => matches!(op(f), 95 | 96 | 97 | 99 | 13 | 53 | 1331 | 1763 | 488),
                    _ => matches!(op(f), 680 | 681 | 99 | 488 | 1292 | 1785),
                })
                .collect();
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len(), "{}", case["Name"]);
            for (frame, want) in actual.iter().zip(expected) {
                compare_frame(frame, want);
            }
            let after = snapshot(&mut sql);
            assert_eq!(
                auction(&after),
                auction(&case["After"]),
                "whole document/revision {}",
                case["Name"]
            );
            for id_owner in ["tcp_account", "foreign_account"] {
                assert_eq!(
                    coin(&after, id_owner),
                    coin(&case["After"], id_owner),
                    "account DanjinCoin {id_owner} {}",
                    case["Name"]
                );
            }
            if opcode == 95 {
                let name = case["Name"].as_str().unwrap();
                for id in ["Owner", "Sibling", "Foreign"] {
                    let role_id = source[id].as_u64().unwrap() as u16;
                    let src = physical_role(&case["After"], role_id).state().unwrap();
                    let native = physical_role(&after, role_id).state().unwrap();
                    for key in ["mail_receipts", "gold", "cera", "inventory"] {
                        assert_eq!(src[key], native[key], "physical role {id} {key} {name}");
                    }
                }
                let amount = match name {
                    "coin-header-fault" => 1,
                    "coin-second-letter" => 10,
                    _ => 0,
                };
                assert_eq!(
                    coin(&after, "tcp_account") - coin(&before, "tcp_account"),
                    amount
                );
                let ack = actual.iter().find(|f| op(f) == 95).unwrap();
                assert_eq!(
                    u32::from_le_bytes(ack[17..21].try_into().unwrap()),
                    u32::from(amount > 0)
                );
                if fault == "header" || fault == "world" {
                    assert_eq!(
                        auction(&before),
                        auction(&after),
                        "failed save leaves SQL mail unchanged"
                    );
                }
            }
            evidence.push(json!({"Account":owner,"Name":case["Name"],"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
        }
        drop(client);
    }
    drop(game);
    drop(auth);
    assert_eq!(evidence.len(), 16);
    std::fs::write(
        std::env::var("RUST_JOURNEY_COIN_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_JOURNEY_COIN_PASS cases=16 SQL=actual TCP=actual");
}
