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
    let mut mid = 11u32.to_le_bytes().to_vec();
    mid.extend_from_slice(b"tcp_account");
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
fn festival(snapshot: &Value) -> Value {
    for document in snapshot["Documents"].as_array().unwrap() {
        if document["Key"] == "auction-mailbox" {
            let payload: Value = serde_json::from_str(document["Raw"].as_str().unwrap()).unwrap();
            return payload["Festivals"]["tcp_account"].clone();
        }
    }
    Value::Null
}
fn time(snapshot: &Value) -> (u64, u64) {
    let value = festival(snapshot);
    (
        value["ExploreTime"]["Through"].as_u64().unwrap_or(0),
        value["ExploreTime"]["TotalMs"].as_u64().unwrap_or(0),
    )
}
fn without_clock(snapshot: &Value) -> Value {
    let (_, mut doc) = auction(snapshot);
    if let Some(owner) = doc["Festivals"]["tcp_account"].as_object_mut() {
        owner.remove("ExploreTime");
    }
    doc
}
fn power(snapshot: &Value) -> i64 {
    festival(snapshot)["Journey"]["Power"].as_i64().unwrap()
}
fn claim_body(event: u32, slot: i32) -> Vec<u8> {
    [event.to_le_bytes(), slot.to_le_bytes()].concat()
}
fn compare_retry_frame(actual: &[u8], source: &Value, native_after: &Value, source_after: &Value) {
    if op(actual) != 1785 {
        compare_frame(actual, source);
        return;
    }
    let expected = decode(source);
    let offset = 16 + 6 + 6 * 6;
    let native_time = (time(native_after).1 / 1000).min(i32::MAX as u64) as u32;
    let source_time = (time(source_after).1 / 1000).min(i32::MAX as u64) as u32;
    assert_eq!(&actual[offset..offset + 4], &native_time.to_le_bytes());
    assert_eq!(&expected[offset..offset + 4], &source_time.to_le_bytes());
    assert_eq!(&actual[..7], &expected[..7]);
    assert_eq!(&actual[13..offset], &expected[13..offset]);
    assert_eq!(&actual[offset + 4..], &expected[offset + 4..]);
}
#[test]
#[ignore = "actual pinned C# TCP, Rust TCP, physical SQL; Actions only"]
fn source_journey_claim_tcp_sql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_CLAIM_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 42);
    let database = std::env::var("RUST_JOURNEY_CLAIM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_claim_rust_")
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
    let mut evidence = Vec::new();
    let mut disconnect_evidence = Value::Null;
    for session in source["Sessions"].as_array().unwrap() {
        let master = session["Master"].as_bool().unwrap();
        let cases: Vec<_> = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Master"] == master)
            .collect();
        assert_eq!(cases.len(), if master { 26 } else { 16 });
        let first_time = cases[0]["Now"].as_u64().unwrap();
        let schedule = JourneySchedule::from_json(&session["Settings"].to_string()).unwrap();
        assert_eq!(schedule.enabled, master);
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
        let config_path =
            std::path::PathBuf::from(std::env::var("RUST_JOURNEY_CLAIM_EVIDENCE").unwrap())
                .with_file_name(format!("native-activities-{master}.json"));
        std::fs::write(&config_path, session["Settings"].to_string()).unwrap();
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
        let mut client = connect(auth_address, address, session);
        let mut secondary: Option<Client> = None;
        let mut last_at = first_time;
        let mut last_tick = 1_000_000;
        for (index, case) in cases.iter().enumerate() {
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let peer = case["Peer"].as_bool().unwrap();
            let before = snapshot(&mut sql);
            let (before_through, before_total) = time(&case["Before"]);
            let (through, total) = time(&case["After"]);
            let now = if master && opcode == 4 && !peer {
                let future = cases[index + 1..]
                    .iter()
                    .find(|c| time(&c["After"]).1 > total)
                    .expect("source first actual playtime credit");
                let (future_through, future_total) = time(&future["After"]);
                future_through - (future_total - total)
            } else if master && total > before_total {
                through
            } else {
                case["Now"].as_u64().unwrap().max(last_at)
            };
            // The elapsed input is recovered solely from the original
            // persisted credited interval, not from the expected packet bytes.
            // Wall and monotonic clocks are independent in the source.
            last_tick += if master && total > before_total {
                total - before_total
            } else if opcode == 4 {
                now - last_at
            } else {
                0
            };
            clock.0.store(now, Ordering::SeqCst);
            clock.1.store(last_tick, Ordering::SeqCst);
            last_at = now;
            if case["Name"] == "peer-entry" {
                let mut peer_session = (*session).clone();
                peer_session["LoginReply"] = session["PeerLoginReply"].clone();
                peer_session["RosterFrames"] = session["PeerRosterFrames"].clone();
                secondary = Some(connect(auth_address, address, &peer_session));
            }
            let fault = case["Fault"].as_bool().unwrap();
            let header_fault = case["HeaderFault"].as_bool().unwrap();
            if header_fault {
                sql.query_drop("CREATE TRIGGER journey_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real mailbox header commit failure'; END IF; END").unwrap();
            } else if fault {
                sql.query_drop("CREATE TRIGGER journey_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real journey reward commit failure'; END IF; END").unwrap();
            }
            let transport = if peer {
                secondary.as_mut().expect("actual opened peer")
            } else {
                &mut client
            };
            let frames = transport.exchange(opcode, &decode(&case["Body"]));
            if fault || header_fault {
                sql.query_drop("DROP TRIGGER journey_claim_fault").unwrap();
            }

            let actual: Vec<_> = frames
                .iter()
                .filter(|f| {
                    matches!(op(f), 680 | 681 | 1292 | 1785 | 108)
                        || opcode == 680 && matches!(op(f), 99 | 488)
                        || matches!(opcode, 95 | 96 | 134)
                            && matches!(op(f), 95 | 96 | 97 | 99 | 134 | 488 | 13 | 53)
                })
                .collect();
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len(), "{}", case["Name"]);
            for (frame, want) in actual.iter().zip(expected) {
                compare_frame(frame, want);
            }
            let after = snapshot(&mut sql);
            if opcode == 4 && master && !peer {
                let old = festival(&case["Before"]);
                let new = festival(&case["After"]);
                assert_eq!(old["Journey"]["Version"], 11);
                assert_eq!(new["Journey"]["Version"], 12);
                assert_eq!(new["Journey"]["Progress"][0], 10);
                assert_eq!(new["Journey"]["TodayProper"], 0);
                assert_eq!(new["Journey"]["TodayMonsters"], 0);
                assert_eq!(new["Journey"]["WeekProper"], 0);
                assert_eq!(festival(&after)["Journey"], new["Journey"]);
            }
            if opcode == 680 {
                for field in ["Accounts", "Characters", "Revision", "Globals"] {
                    assert_eq!(before[field], after[field], "C681 mutated unrelated SQL");
                }
                let source_book = festival(&case["After"]);
                let native_book = festival(&after);
                if master && case["Phase"] == "Town" {
                    assert_eq!(
                        native_book["Journey"], source_book["Journey"],
                        "book persistence {}",
                        case["Name"]
                    );
                    assert_eq!(
                        native_book["ExploreTime"], source_book["ExploreTime"],
                        "time persistence {} source prior through {before_through}",
                        case["Name"]
                    );
                } else {
                    assert_eq!(before, after, "closed/unselected request mutated SQL");
                }
            }
            if case["Name"] == "peer-stale" || case["Name"] == "peer-retry" {
                let ack = actual.iter().find(|f| op(f) == 680).unwrap();
                assert_eq!(ack[16], u8::from(case["Name"] == "peer-retry"));
                let old = festival(&case["Before"]);
                let updated = festival(&case["After"]);
                if case["Name"] == "peer-stale" {
                    assert_eq!(old["Journey"], updated["Journey"]);
                } else {
                    assert_eq!(
                        updated["Journey"]["Version"].as_i64().unwrap(),
                        old["Journey"]["Version"].as_i64().unwrap() + 1
                    );
                }
            }
            if opcode == 95 {
                let ack = actual.iter().find(|f| op(f) == 95).unwrap();
                assert_eq!(
                    u32::from_le_bytes(ack[17..21].try_into().unwrap()),
                    u32::from(
                        case["Name"] == "seeded-wallet-and-ordinary-attachment"
                            || case["Name"] == "seeded-header-fault"
                    )
                );
                let row_state = |snap: &Value, index: usize| {
                    let row: CharacterRecord =
                        serde_json::from_str(snap["Characters"][index].as_str().unwrap()).unwrap();
                    row.state().unwrap()
                };
                for index in 0..2 {
                    let src = row_state(&case["After"], index);
                    let native = row_state(&after, index);
                    for key in ["gold", "cera", "mail_receipts", "inventory"] {
                        assert_eq!(src[key], native[key], "C95 physical role {index} {key}");
                    }
                }
            }
            if case["Name"] == "seeded-header-fault" {
                assert_eq!(
                    auction(&before),
                    auction(&after),
                    "failed header CAS leaves original SQL payload/revision"
                );
                let wallet = |snap: &Value| {
                    let row: CharacterRecord =
                        serde_json::from_str(snap["Characters"][0].as_str().unwrap()).unwrap();
                    row.state().unwrap()["gold"].as_i64().unwrap()
                };
                assert_eq!(
                    wallet(&after) - wallet(&before),
                    7,
                    "real role/wallet grant survives later document failure"
                );
            }
            if matches!(
                case["Name"].as_str(),
                Some("peer-stale" | "seeded-header-fault-replay")
            ) {
                let (_, doc) = auction(&after);
                let mail = doc["Mails"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|m| m["Id"] == 2)
                    .unwrap();
                assert_eq!(
                    mail["Claimed"], true,
                    "shared live header carried through Journey save"
                );
            }
            let source_doc = auction(&case["After"]);
            let rust_doc = auction(&after);
            assert_eq!(
                source_doc, rust_doc,
                "entire auction document/revision {}",
                case["Name"]
            );
            evidence.push(json!({"Master":master,"Peer":peer,"Name":case["Name"],"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
        }
        if master {
            drop(secondary.take());
            let reset = &source["Disconnect"];
            assert_eq!(reset["Blocked"], true);
            let mut fixture = (*session).clone();
            fixture["LoginReply"] = reset["LoginReply"].clone();
            fixture["RosterFrames"] = reset["RosterFrames"].clone();
            let reset_now = reset["Requested"].as_u64().unwrap().max(last_at);
            clock.0.store(reset_now, Ordering::SeqCst);
            clock
                .1
                .store(last_tick + (reset_now - last_at), Ordering::SeqCst);
            let mut transport = connect(auth_address, address, &fixture);
            let entry = transport.exchange(4, &[1, 0]);
            assert!(entry.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
            let before = snapshot(&mut sql);
            assert_eq!(without_clock(&before), without_clock(&reset["Before"]));
            sql.query_drop("CREATE TRIGGER journey_claim_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN DO SLEEP(2); END IF; END").unwrap();
            transport.send(680, &claim_body(389, 1));
            let mut blocked = false;
            for _ in 0..150 {
                let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
                if count.unwrap_or(0) > 0 {
                    blocked = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(blocked, "actual native reward SQL delay observed");
            let socket = socket2::Socket::from(transport.stream);
            socket.set_linger(Some(Duration::ZERO)).unwrap();
            drop(socket);
            for _ in 0..300 {
                if power(&snapshot(&mut sql)) != power(&before) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(
                power(&snapshot(&mut sql)),
                power(&before) + 20,
                "reward remains committed after real TCP reset"
            );
            std::thread::sleep(Duration::from_millis(300));
            sql.query_drop("DROP TRIGGER journey_claim_delay").unwrap();
            let committed = snapshot(&mut sql);
            assert_eq!(
                without_clock(&committed),
                without_clock(&reset["Committed"])
            );
            fixture["LoginReply"] = reset["RetryLoginReply"].clone();
            fixture["RosterFrames"] = reset["RetryRosterFrames"].clone();
            let mut retry = connect(auth_address, address, &fixture);
            assert!(
                retry
                    .exchange(4, &[1, 0])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
            );
            let retry_before = snapshot(&mut sql);
            let frames = retry.exchange(680, &claim_body(389, 1));
            let actual: Vec<_> = frames
                .iter()
                .filter(|f| matches!(op(f), 680 | 488 | 1292 | 1785))
                .collect();
            let expected = reset["RetryFrames"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len());
            let retry_after = snapshot(&mut sql);
            for (frame, want) in actual.iter().zip(expected) {
                compare_retry_frame(frame, want, &retry_after, &reset["RetryAfter"]);
            }
            assert_eq!(power(&retry_after), power(&committed));
            assert_eq!(
                without_clock(&retry_after),
                without_clock(&reset["RetryAfter"])
            );
            assert_eq!(without_clock(&retry_before), without_clock(&retry_after));
            disconnect_evidence = json!({"Blocked":blocked,"Before":before,"Committed":committed,"RetryBefore":retry_before,"RetryAfter":retry_after,"RetryFrames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()});
            let _ = retry.exchange(7, &[]);
            drop(retry);
        }
        drop(secondary);
        drop(client);
        drop(game);
        drop(auth);
    }
    assert_eq!(evidence.len(), 42);
    std::fs::write(
        std::env::var("RUST_JOURNEY_CLAIM_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"Cases":evidence,"Disconnect":disconnect_evidence})).unwrap(),
    )
    .unwrap();
    println!("NATIVE_JOURNEY_CLAIM_PASS cases=42 source=actual-TCP native=actual-TCP SQL=actual");
}
