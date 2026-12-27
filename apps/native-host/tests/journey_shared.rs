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
fn book(snapshot: &Value, account: &str) -> Value {
    document(snapshot).1["Festivals"][account]["Journey"].clone()
}
fn time(snapshot: &Value, account: &str) -> (u64, u64) {
    let v = document(snapshot).1["Festivals"][account]["ExploreTime"].clone();
    (
        v["Through"].as_u64().unwrap_or(0),
        v["TotalMs"].as_u64().unwrap_or(0),
    )
}
fn scoped(frames: &[Vec<u8>], opcode: u16) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| {
            if matches!(opcode, 4 | 7) {
                matches!(op(f), 108 | 1292 | 1785)
            } else {
                matches!(op(f), 680 | 681 | 1292 | 1785 | 99 | 488 | 108)
            }
        })
        .collect()
}
fn mail_times(document: &Value) -> BTreeMap<u64, (i64, i64)> {
    let mails = document["Mails"].as_array().unwrap();
    let times: BTreeMap<_, _> = mails
        .iter()
        .map(|m| {
            (
                m["Id"].as_u64().unwrap(),
                (
                    m["CreatedAt"].as_i64().unwrap(),
                    m["ExpiresAt"].as_i64().unwrap(),
                ),
            )
        })
        .collect();
    assert_eq!(times.len(), mails.len(), "unique original mail IDs");
    times
}
fn compare_docs(
    native_before: &Value,
    native_after: &Value,
    source_before: &Value,
    source_after: &Value,
    now: u64,
    clock_after: u64,
    account: &str,
) {
    let (ar, mut a) = document(native_after);
    let (br, mut b) = document(source_after);
    let prior_native = mail_times(&document(native_before).1);
    let prior_source = mail_times(&document(source_before).1);
    let native_times = mail_times(&a);
    let source_times = mail_times(&b);
    assert!(prior_native.keys().eq(prior_source.keys()));
    assert!(native_times.keys().eq(source_times.keys()));
    let first = i64::try_from(now / 1000).unwrap();
    let last = i64::try_from(clock_after / 1000).unwrap();
    assert!(first <= last);
    // The original reads the external UTC clock separately for each
    // CreatedAt and ExpiresAt assignment; a real request can cross a
    // second. Verify both real source readings against the observed
    // request window and the native readings against its injected clock,
    // and require all previously stored timestamps to remain unchanged.
    // Compare every other document property exactly below.
    for mail in a["Mails"].as_array_mut().unwrap() {
        let id = mail["Id"].as_u64().unwrap();
        let actual = native_times[&id];
        let expected = source_times[&id];
        if let (Some(prior_a), Some(prior_b)) = (prior_native.get(&id), prior_source.get(&id)) {
            assert_eq!(actual, *prior_a, "native existing mail {id} clock");
            assert_eq!(expected, *prior_b, "source existing mail {id} clock");
        } else {
            assert!(!prior_native.contains_key(&id) && !prior_source.contains_key(&id));
            assert_eq!(mail["ToAccount"].as_str(), Some(account));
            assert_eq!(mail["Sender"], "土罐");
            assert_eq!(mail["Title"], "阿拉德流浪之旅");
            assert_eq!(actual, (first, first + 30 * 86400), "native new mail {id}");
            assert!((first..=last).contains(&expected.0));
            let source_expire_read = expected.1 - 30 * 86400;
            assert!((expected.0..=last).contains(&source_expire_read));
            assert_eq!(
                dof100_native_host::journey::service_day(expected.0).unwrap(),
                dof100_native_host::journey::service_day(first).unwrap()
            );
        }
        // Only separately validated external clock fields are substituted
        // in this comparison copy. Evidence and original SQL are untouched.
        mail["CreatedAt"] = json!(expected.0);
        mail["ExpiresAt"] = json!(expected.1);
    }
    for account in ["tcp_account", "foreign_account"] {
        let av = a["Festivals"][account]
            .as_object_mut()
            .unwrap()
            .remove("ExploreTime")
            .unwrap();
        let bv = b["Festivals"][account]
            .as_object_mut()
            .unwrap()
            .remove("ExploreTime")
            .unwrap();
        assert!(av["TotalMs"].as_i64().unwrap() >= 0 && bv["TotalMs"].as_i64().unwrap() >= 0);
    }
    assert_eq!(
        a, b,
        "complete non-clock shared document (Rust revision {ar}, source {br})"
    );
}
fn compare_scope(
    actual: &[&Vec<u8>],
    expected: &Value,
    account: &str,
    a_before: &Value,
    a_after: &Value,
    b_before: &Value,
    b_after: &Value,
) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "scoped raw count actual {:?} expected {:?}",
        actual.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expected.iter().map(|v| op(&decode(v))).collect::<Vec<_>>()
    );
    for (a, want) in actual.iter().zip(expected) {
        if op(a) != 1785 {
            compare_frame(a, want);
            continue;
        }
        let mut aa = (*a).clone();
        let mut bb = decode(want);
        let offset = 16 + 6 + 6 * 6;
        let read = |f: &[u8]| {
            u64::from(u32::from_le_bytes(
                f[offset..offset + 4].try_into().unwrap(),
            ))
        };
        let (a0, a1) = (
            time(a_before, account).1 / 1000,
            time(a_after, account).1 / 1000,
        );
        let (b0, b1) = (
            time(b_before, account).1 / 1000,
            time(b_after, account).1 / 1000,
        );
        assert!((a0..=a1).contains(&read(&aa)));
        assert!((b0..=b1).contains(&read(&bb)));
        // Only real concurrently credited online time may differ; compare
        // the entire remaining raw frame and independently validate bounds.
        aa[offset..offset + 4].fill(0);
        bb[offset..offset + 4].fill(0);
        let crc = dof100_wire::checksum(&aa[11..]);
        aa[7..11].copy_from_slice(&crc.to_le_bytes());
        let crc = dof100_wire::checksum(&bb[11..]);
        bb[7..11].copy_from_slice(&crc.to_le_bytes());
        compare_frame(&aa, &json!(STANDARD.encode(bb)));
    }
}
fn wait_blocked(sql: &mut Conn) {
    for _ in 0..150 {
        let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
        if count.unwrap_or(0) > 0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("actual origin SQL delay not observed");
}
fn claim(id: u32, slot: i32) -> Vec<u8> {
    [id.to_le_bytes(), slot.to_le_bytes()].concat()
}
#[test]
#[ignore = "actual pinned C# and native TCP plus MySQL with genuinely pending competing claims; Actions only"]
fn source_journey_shared() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_SHARED_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 31);
    let database = std::env::var("RUST_JOURNEY_SHARED_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_shared_rust_")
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
    let first = cases[0]["Now"].as_u64().unwrap();
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_JOURNEY_SHARED_EVIDENCE").unwrap())
            .with_file_name("activities-source.json");
    std::fs::write(&config_path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first), AtomicU64::new(1_000_000)));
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
    let mut clients: BTreeMap<String, Client> = BTreeMap::new();
    let mut evidence = Vec::new();
    let mut race_evidence = None;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let account = case["Account"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        if name == "foreign-no-race-notices" {
            let race = &source["Concurrent"];
            assert_eq!(race["Blocked"], true);
            let first_now = race["Now"].as_u64().unwrap();
            clock.0.store(first_now, Ordering::SeqCst);
            clock
                .1
                .store(1_000_000 + first_now - first, Ordering::SeqCst);
            let before = snapshot(&mut sql);
            sql.query_drop("CREATE TRIGGER shared_claim_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN DO SLEEP(2); END IF; END").unwrap();
            {
                let a = clients.get_mut("owner").unwrap();
                a.send(680, &claim(312, 0));
                a.send(637, &[]);
            }
            wait_blocked(&mut sql);
            let second_now = race["SecondNow"].as_u64().unwrap();
            clock.0.store(second_now, Ordering::SeqCst);
            clock
                .1
                .store(1_000_000 + second_now - first, Ordering::SeqCst);
            {
                let b = clients.get_mut("sibling").unwrap();
                b.send(680, &claim(312, 0));
                b.send(637, &[]);
            }
            let af = clients.get_mut("owner").unwrap().until_barrier();
            let bf = clients.get_mut("sibling").unwrap().until_barrier();
            let after = snapshot(&mut sql);
            sql.query_drop("DROP TRIGGER shared_claim_delay").unwrap();
            let a = scoped(&af, 680);
            let b = scoped(&bf, 680);
            compare_scope(
                &a,
                &race["OwnerFrames"],
                "tcp_account",
                &before,
                &after,
                &race["Before"],
                &race["After"],
            );
            compare_scope(
                &b,
                &race["PeerFrames"],
                "tcp_account",
                &before,
                &after,
                &race["Before"],
                &race["After"],
            );
            compare_docs(
                &before,
                &after,
                &race["Before"],
                &race["After"],
                first_now,
                race["ClockAfter"].as_u64().unwrap(),
                "tcp_account",
            );
            assert_eq!(a.iter().find(|f| op(f) == 680).unwrap()[16], 1);
            assert_eq!(b.iter().find(|f| op(f) == 680).unwrap()[16], 0);
            assert!(!b.iter().any(|f| op(f) == 99));
            let (_, old) = document(&before);
            let (_, new) = document(&after);
            let letters =
                &new["Mails"].as_array().unwrap()[old["Mails"].as_array().unwrap().len()..];
            assert_eq!(letters.len(), 2);
            assert!(
                letters
                    .iter()
                    .all(|m| m["ToCharId"] == source["Owner"] && m["ToAccount"] == "tcp_account")
            );
            assert_eq!(
                book(&after, "tcp_account")["Version"].as_i64().unwrap(),
                book(&before, "tcp_account")["Version"].as_i64().unwrap() + 1
            );
            assert_eq!(
                book(&after, "foreign_account"),
                book(&before, "foreign_account")
            );
            for k in ["Revision", "Globals", "Accounts", "Characters"] {
                assert_eq!(before[k], after[k]);
            }
            race_evidence = Some(
                json!({"Before":before,"After":after,"OwnerFrames":a.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"PeerFrames":b.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Blocked":true}),
            );
        }
        if name == "owner-no-close-notices" {
            drop(clients.remove("sibling").unwrap());
            std::thread::sleep(Duration::from_millis(1200));
        }
        if name == "owner-unselect" {
            drop(clients.remove("reconnect").unwrap());
            std::thread::sleep(Duration::from_millis(1200));
        }
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock.1.store(1_000_000 + now - first, Ordering::SeqCst);
        if !clients.contains_key(label) {
            let fixture = source["Sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["Label"] == label)
                .unwrap();
            clients.insert(label.to_owned(), connect(auth_address, address, fixture));
        }
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER shared_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual shared claim fault'; END IF; END").unwrap();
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
        let after = snapshot(&mut sql);
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER shared_claim_fault").unwrap();
        }
        let actual = scoped(&frames, opcode);
        compare_scope(
            &actual,
            &case["Frames"],
            account,
            &before,
            &after,
            &case["Before"],
            &case["After"],
        );
        compare_docs(
            &before,
            &after,
            &case["Before"],
            &case["After"],
            now,
            case["ClockAfter"].as_u64().unwrap(),
            account,
        );
        if matches!(opcode, 680 | 681) {
            let ack = actual.iter().find(|f| op(f) == opcode).unwrap();
            assert_eq!(ack[16], u8::from(case["Ok"] == true));
            for k in ["Revision", "Globals", "Accounts", "Characters"] {
                assert_eq!(
                    before[k], after[k],
                    "{name} mutated unrelated server storage"
                );
            }
            if opcode == 680 && case["Ok"] == false {
                assert_eq!(book(&before, account), book(&after, account));
            }
        }
        if opcode == 637 {
            assert!(
                actual.is_empty(),
                "{name}: unsolicited Journey notification"
            );
        }
        if opcode == 4 {
            assert!(
                frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1),
                "{name} actual role select"
            );
        }
        match name {
            "first-period-entry" => {
                let a = book(&before, "tcp_account");
                let b = book(&after, "tcp_account");
                assert_ne!(a["Day"], b["Day"]);
                assert_ne!(a["Week"], b["Week"]);
                assert_eq!(
                    b["Version"].as_i64().unwrap(),
                    a["Version"].as_i64().unwrap() + 1
                );
                assert_eq!(b["WeekLogins"], 1);
            }
            "second-period-entry"
            | "sibling-reselect-shared"
            | "sibling-reconnect-shared"
            | "owner-switch-to-sibling" => {
                assert_eq!(book(&before, "tcp_account"), book(&after, "tcp_account"))
            }
            "foreign-period-entry" | "foreign-valid-own-daily" => {
                assert_eq!(book(&before, "tcp_account"), book(&after, "tcp_account"))
            }
            "sibling-roster-window" => {
                assert!(!actual.iter().any(|f| matches!(op(f), 1292 | 1785)))
            }
            _ => {}
        }
        evidence.push(json!({"Name":name,"Account":account,"Label":label,"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
    }
    assert!(race_evidence.is_some());
    assert_eq!(game.peer_delivery_failures(), 0);
    drop(clients);
    drop(game);
    drop(auth);
    std::fs::write(
        std::env::var("RUST_JOURNEY_SHARED_EVIDENCE").unwrap(),
        serde_json::to_vec(&json!({"Cases":evidence,"Concurrent":race_evidence})).unwrap(),
    )
    .unwrap();
    println!("NATIVE_JOURNEY_SHARED_PASS cases=31 concurrent=2 SQL=actual TCP=actual");
}
