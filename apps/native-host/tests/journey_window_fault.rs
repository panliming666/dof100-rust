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

fn document(snapshot: &Value) -> (i64, Value) {
    let d = snapshot["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    (
        d["Revision"].as_i64().unwrap(),
        serde_json::from_str(d["Raw"].as_str().unwrap()).unwrap(),
    )
}
fn time(snapshot: &Value) -> (u64, u64) {
    let (_, doc) = document(snapshot);
    let v = &doc["Festivals"]["tcp_account"]["ExploreTime"];
    (
        v["Through"].as_u64().unwrap_or(0),
        v["TotalMs"].as_u64().unwrap_or(0),
    )
}
fn applied(snapshot: &Value) -> i64 {
    document(snapshot).1["Festivals"]["tcp_account"]["Journey"]["DismantledApplied"]
        .as_i64()
        .unwrap()
}
fn book(snapshot: &Value) -> Value {
    document(snapshot).1["Festivals"]["tcp_account"]["Journey"].clone()
}
fn compare_document(rust: &Value, source: &Value) {
    let (rr, mut r) = document(rust);
    let (sr, mut s) = document(source);
    let rt = r["Festivals"]["tcp_account"]["ExploreTime"].take();
    let st = s["Festivals"]["tcp_account"]["ExploreTime"].take();
    // A real RST may credit a longer closing interval in the original host.
    // All remaining account/festival/mail fields must be byte-equivalent JSON.
    assert_eq!(
        r, s,
        "complete non-time auction document; Rust rev {rr}, source {sr}"
    );
    assert!(rt["TotalMs"].as_i64().unwrap_or(0) >= 0 && st["TotalMs"].as_i64().unwrap_or(0) >= 0);
}
fn compare_window_frame(actual: &[u8], expected: &Value, after: &Value, source_after: &Value) {
    if op(actual) != 1785 {
        compare_frame(actual, expected);
        return;
    }
    let mut a = actual.to_vec();
    let mut s = decode(expected);
    // N1785's online counter is progress slot 6, exactly persisted TotalMs/1000.
    let at = 16 + 6 + 6 * 6;
    let value = |b: &[u8]| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    assert_eq!(u64::from(value(&a)), time(after).1 / 1000);
    assert_eq!(u64::from(value(&s)), time(source_after).1 / 1000);
    a[at..at + 4].fill(0);
    s[at..at + 4].fill(0);
    let c = dof100_wire::checksum(&a[11..]);
    a[7..11].copy_from_slice(&c.to_le_bytes());
    let c = dof100_wire::checksum(&s[11..]);
    s[7..11].copy_from_slice(&c.to_le_bytes());
    compare_frame(&a, &json!(STANDARD.encode(s)));
}
fn set_fact(sql: &mut Conn, count: i64) {
    let before = snapshot(sql);
    let mut globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    globals["AdventureAccounts"]["tcp_account"]["JourneyDismantled"] = json!(count);
    sql.exec_drop("UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1 AND revision=:revision",params!{"globals"=>globals.to_string(),"revision"=>before["Revision"].as_i64().unwrap()}).unwrap();
    assert_eq!(sql.affected_rows(), 1);
}
fn trigger(sql: &mut Conn, mode: &str) {
    let applied = "JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.DismantledApplied')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.DismantledApplied')";
    let explored = "JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.ExploreTime.TotalMs')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.ExploreTime.TotalMs')";
    let condition = if mode == "ack-delay" {
        explored
    } else {
        applied
    };
    let action = if mode == "projection-fail" {
        "SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='journey projection fault'"
    } else {
        "DO SLEEP(2)"
    };
    sql.query_drop(format!("CREATE TRIGGER window_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND {condition} THEN {action}; END IF; END")).unwrap();
}
fn blocked(sql: &mut Conn) -> bool {
    sql.query_first::<u64,_>("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap().unwrap_or(0)>0
}
fn wait_blocked(sql: &mut Conn) {
    for _ in 0..150 {
        if blocked(sql) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("Actual Rust SQL delay not observed");
}
fn wait_unblocked(sql: &mut Conn) {
    for _ in 0..400 {
        if !blocked(sql) {
            std::thread::sleep(Duration::from_millis(300));
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("actual Rust SQL delay never completed");
}
#[test]
#[ignore = "actual C# TCP/SQL and native TCP/SQL, plus exact adjacent send boundary; Actions only"]
fn source_journey_window_faults() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_WINDOW_FAULT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    let database = std::env::var("RUST_JOURNEY_WINDOW_FAULT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_window_fault_rust_")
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
    let first_time = cases[0]["Now"].as_u64().unwrap();
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_JOURNEY_WINDOW_FAULT_EVIDENCE").unwrap())
            .with_file_name("activities-source.json");
    std::fs::write(&config_path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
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
    let mut clients = BTreeMap::new();
    let mut evidence = Vec::new();
    let mut last_at = first_time;
    let mut last_tick = 1_000_000;
    for (index, case) in cases.iter().enumerate() {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let (_, before_total) = time(&case["Before"]);
        let (through, total) = time(&case["After"]);
        let now = if opcode == 4 && index + 1 < cases.len() {
            let (future_through, future_total) = time(&cases[index + 1]["After"]);
            future_through
                .saturating_sub(future_total.saturating_sub(total))
                .max(last_at)
        } else if total > before_total {
            through.max(last_at)
        } else {
            case["Now"].as_u64().unwrap().max(last_at)
        };
        last_tick += if total > before_total {
            total - before_total
        } else if opcode == 4 {
            now - last_at
        } else {
            0
        };
        clock.0.store(now, Ordering::SeqCst);
        clock.1.store(last_tick, Ordering::SeqCst);
        last_at = now;
        if !clients.contains_key(label) {
            let fixture = source["Sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["Label"] == label)
                .unwrap();
            clients.insert(label.to_owned(), connect(auth_address, address, fixture));
        }
        if let Some(fact) = case["Fact"].as_i64() {
            set_fact(&mut sql, fact);
        }
        let mode = case["Mode"].as_str();
        if let Some(mode) = mode {
            trigger(&mut sql, mode);
        }
        let before = snapshot(&mut sql);
        let body = decode(&case["Body"]);
        let frames = if case["Reset"] == true {
            let mut client = clients.remove(label).unwrap();
            client.send(opcode, &body);
            let frames = if mode == Some("projection-delay") {
                let ack = client.frame();
                assert_eq!((ack[0], op(&ack), ack[16]), (1, 681, 1));
                vec![ack]
            } else {
                vec![]
            };
            wait_blocked(&mut sql);
            let socket = socket2::Socket::from(client.stream);
            socket.set_linger(Some(Duration::ZERO)).unwrap();
            drop(socket);
            wait_unblocked(&mut sql);
            frames
        } else {
            clients.get_mut(label).unwrap().exchange(opcode, &body)
        };
        let after = snapshot(&mut sql);
        if mode.is_some() {
            sql.query_drop("DROP TRIGGER window_fault").unwrap();
        }
        let actual: Vec<_> = frames
            .iter()
            .filter(|f| matches!(op(f), 681 | 1292 | 1785 | 108 | 680 | 488))
            .collect();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{name} actual {:?}",
            actual.iter().map(|f| op(f)).collect::<Vec<_>>()
        );
        for (a, b) in actual.iter().zip(expected) {
            compare_window_frame(a, b, &after, &case["After"]);
        }
        compare_document(&after, &case["After"]);
        if opcode != 4 {
            for key in ["Revision", "Globals", "Accounts", "Characters"] {
                assert_eq!(
                    before[key], after[key],
                    "{name} window must not change physical world/role"
                );
            }
        }
        match name {
            "failed-dismantled-sync" | "stale-view-rejected" => assert_eq!(applied(&after), 5),
            "retry-sync" | "repeat-same-fact" => assert_eq!(applied(&after), 14),
            "reset-after-ack" | "reconnect-applied" | "reset-before-ack" => {
                assert_eq!(applied(&after), 19)
            }
            "reconnect-not-applied" | "repeat-final" => assert_eq!(applied(&after), 23),
            _ => {}
        }
        if name == "stale-view-rejected" {
            assert_eq!(actual.iter().find(|f| op(f) == 680).unwrap()[16], 0);
        }
        if name == "repeat-same-fact" || name == "repeat-final" {
            assert_eq!(book(&before), book(&after));
        }
        evidence.push(json!({"Name":name,"Label":label,"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    drop(clients);
    drop(game);
    drop(auth);
    let mut boundaries = Vec::new();
    for case in source["Boundaries"].as_array().unwrap() {
        // Isolated actual SQL restored from the source's exact image at the
        // publisher boundary, not from the expected frame or After document.
        sql.query_drop("DELETE FROM cn100_documents").unwrap();
        sql.query_drop("DELETE FROM cn100_characters").unwrap();
        sql.query_drop("DELETE FROM cn100_accounts").unwrap();
        seed(&mut sql, &json!({"Initial":case["Before"]}));
        let before = snapshot(&mut sql);
        let owned = store.account_snapshot("tcp_account").unwrap();
        let row = &owned.characters[0];
        let fact = owned.globals["AdventureAccounts"]["tcp_account"]["JourneyDismantled"]
            .as_i64()
            .unwrap();
        let mut cache = Some(store.load_journey_document().unwrap());
        let mut shown: Option<dof100_native_host::journey::JourneyView> =
            serde_json::from_value(case["PriorShown"].clone()).unwrap();
        let schedule = shown.as_ref().unwrap().schedule;
        let cached = cache.as_ref().unwrap();
        let projection = dof100_native_host::journey::NativeJourneyCatalog::pinned()
            .unwrap()
            .projection(
                cached.document.as_ref(),
                row,
                case["Now"].as_i64().unwrap(),
                schedule,
                fact,
            )
            .unwrap();
        let saved = store.commit_journey_projection(cached, projection).unwrap();
        let fail = case["Fail"].as_u64().unwrap() as u16;
        let mut successful = Vec::new();
        let mut failed = None;
        let result = saved.publish(&mut cache, &mut shown, |packet| {
            let frame = dof100_wire::encode_native_server_packet(
                dof100_wire::MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                0,
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            if packet.opcode == fail {
                failed = Some(frame);
                return Err(io::Error::other("exact native publisher boundary"));
            }
            successful.push(frame);
            Ok(())
        });
        assert!(result.is_err());
        assert!(shown.is_none());
        let after = snapshot(&mut sql);
        assert_eq!(cache.unwrap().revision, document(&after).0);
        assert_eq!(
            document(&after),
            document(&case["After"]),
            "source exact notification boundary physical commit"
        );
        for key in ["Revision", "Globals", "Accounts", "Characters"] {
            assert_eq!(before[key], after[key]);
        }
        assert_eq!(successful.len(), case["Frames"].as_array().unwrap().len());
        for (a, b) in successful.iter().zip(case["Frames"].as_array().unwrap()) {
            compare_frame(a, b);
        }
        let failed = failed.unwrap();
        compare_frame(&failed, &case["FailedFrame"]);
        boundaries.push(json!({"Fail":fail,"Frames":successful.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"FailedFrame":STANDARD.encode(failed),"Before":before,"After":after,"AfterShown":shown}));
    }
    assert_eq!(boundaries.len(), 2);
    std::fs::write(
        std::env::var("RUST_JOURNEY_WINDOW_FAULT_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"Cases":evidence,"Boundaries":boundaries})).unwrap(),
    )
    .unwrap();
    println!("NATIVE_JOURNEY_WINDOW_FAULT_PASS cases=10 boundaries=2 SQL=actual TCP=actual");
}
