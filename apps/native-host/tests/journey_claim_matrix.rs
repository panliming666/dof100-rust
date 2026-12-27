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
fn time(snapshot: &Value, account: &str) -> (u64, u64) {
    let b = document(snapshot).1["Festivals"][account]["ExploreTime"].clone();
    (
        b["Through"].as_u64().unwrap_or(0),
        b["TotalMs"].as_u64().unwrap_or(0),
    )
}
fn book(snapshot: &Value, account: &str) -> Value {
    document(snapshot).1["Festivals"][account]["Journey"].clone()
}
fn new_mail_count(before: &Value, after: &Value) -> usize {
    let a = document(before).1;
    let b = document(after).1;
    b["Mails"].as_array().unwrap().len() - a["Mails"].as_array().unwrap().len()
}
type MailTimes = BTreeMap<u64, (i64, i64, i64, i64)>;
fn compare_document(rust: &Value, source: &Value, case: &Value, times: &mut MailTimes) {
    let (rr, mut r) = document(rust);
    let (sr, mut s) = document(source);
    assert_eq!(rr, sr, "document revision {}", case["Name"]);
    let a = r["Mails"].as_array_mut().unwrap();
    let b = s["Mails"].as_array_mut().unwrap();
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter_mut().zip(b) {
        let id = x["Id"].as_u64().unwrap();
        assert_eq!(Some(id), y["Id"].as_u64());
        let get = |v: &Value, k: &str| v[k].as_i64().unwrap();
        let t = (
            get(x, "CreatedAt"),
            get(x, "ExpiresAt"),
            get(y, "CreatedAt"),
            get(y, "ExpiresAt"),
        );
        if let Some(prior) = times.get(&id) {
            assert_eq!(&t, prior);
        } else {
            let start = case["Now"].as_i64().unwrap() / 1000;
            let end = case["ClockAfter"].as_i64().unwrap() / 1000;
            assert!(
                (start..=end).contains(&t.0) && (start..=end).contains(&t.2),
                "mail {id} outside actual source request span"
            );
            assert_eq!(t.1 - t.0, 30 * 86400);
            assert!((30 * 86400..=30 * 86400 + 1).contains(&(t.3 - t.2)));
            times.insert(id, t);
        }
        // Only genuine creation/expiry timestamps are normalized after their
        // creation interval and immutable subsequent reads were verified.
        x.as_object_mut().unwrap().remove("CreatedAt");
        x.as_object_mut().unwrap().remove("ExpiresAt");
        y.as_object_mut().unwrap().remove("CreatedAt");
        y.as_object_mut().unwrap().remove("ExpiresAt");
    }
    assert_eq!(r, s, "complete reward document {}", case["Name"]);
}
fn scoped(frames: &[Vec<u8>], opcode: u16) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| {
            matches!(op(f), 680 | 681 | 1292 | 1785 | 108)
                || opcode == 680 && matches!(op(f), 99 | 488)
        })
        .collect()
}
fn claim_slot(body: &[u8]) -> (u32, i32) {
    (
        u32::from_le_bytes(body[..4].try_into().unwrap()),
        i32::from_le_bytes(body[4..8].try_into().unwrap()),
    )
}
fn publisher_frame(packet: &dof100_native_host::town_entry::EntryPacket) -> Vec<u8> {
    dof100_wire::encode_native_server_packet(
        dof100_wire::MessageKey {
            class: packet.class,
            opcode: packet.opcode,
        },
        0,
        &packet.body,
        packet.compressed,
    )
    .unwrap()
}
#[test]
#[ignore = "actual C# and native TCP/MySQL full reward matrix plus exact production send-prefix failure checks; Actions only"]
fn source_journey_claim_matrix() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_CLAIM_MATRIX_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 314);
    let database = std::env::var("RUST_JOURNEY_CLAIM_MATRIX_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_claim_matrix_rust_")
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
        std::path::PathBuf::from(std::env::var("RUST_JOURNEY_CLAIM_MATRIX_EVIDENCE").unwrap())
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
    let mut mail_times = MailTimes::new();
    let mut successes = 0;
    let mut failures = 0;
    for (index, case) in cases.iter().enumerate() {
        let account = case["Account"].as_str().unwrap();
        let name = case["Name"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let (_, before_total) = time(&case["Before"], account);
        let (through, total) = time(&case["After"], account);
        let now = if opcode == 4 && index + 1 < cases.len() {
            let (t, n) = time(&cases[index + 1]["After"], account);
            t.saturating_sub(n.saturating_sub(total)).max(last_at)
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
        if !clients.contains_key(account) {
            let fixture = source["Sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["Account"] == account)
                .unwrap();
            clients.insert(account.to_owned(), connect(auth_address, address, fixture));
            if account == "short" {
                sql.query_drop("CREATE TRIGGER matrix_login_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.short.Journey.Progress[0]')<>JSON_EXTRACT(OLD.payload,'$.Festivals.short.Journey.Progress[0]') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original login save rejected'; END IF; END").unwrap();
            }
        }
        if account == "short" && opcode == 7 {
            sql.query_drop("DROP TRIGGER matrix_login_fault").unwrap();
        }
        let before = snapshot(&mut sql);
        let frames = clients
            .get_mut(account)
            .unwrap()
            .exchange(opcode, &decode(&case["Body"]));
        let after = snapshot(&mut sql);
        let actual = scoped(&frames, opcode);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{account}/{name}: actual {:?}",
            actual.iter().map(|f| op(f)).collect::<Vec<_>>()
        );
        for (a, b) in actual.iter().zip(expected) {
            compare_frame(a, b);
        }
        compare_document(&after, &case["After"], case, &mut mail_times);
        if opcode == 680 {
            for key in ["Revision", "Globals", "Accounts", "Characters"] {
                assert_eq!(
                    before[key], after[key],
                    "{name} claim illegally mutates world/role"
                );
            }
            let ack = actual.iter().find(|f| op(f) == 680).unwrap();
            let ok = case["Ok"] == true;
            assert_eq!(ack[16], u8::from(ok));
            if ok {
                successes += 1;
                assert_eq!(
                    book(&after, account)["Version"].as_i64().unwrap(),
                    book(&before, account)["Version"].as_i64().unwrap() + 1
                );
            } else {
                failures += 1;
                assert_eq!(book(&before, account), book(&after, account));
                assert_eq!(new_mail_count(&before, &after), 0);
            }
        }
        evidence.push(json!({"Name":name,"Account":account,"Frames":actual.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Before":before,"After":after}));
        if opcode == 7 {
            drop(clients.remove(account));
        }
    }
    assert_eq!(successes, 235);
    assert_eq!(failures, 69);
    let final_image = snapshot(&mut sql);
    let low = book(&final_image, "low");
    let high = book(&final_image, "high");
    assert_eq!(low["Gifts"].as_u64().unwrap(), (1 << 16) - 1);
    assert_eq!(high["Gifts"].as_u64().unwrap(), (1 << 27) - 1);
    for b in [low, high] {
        assert_eq!(b["Taken"], json!(vec![9; 12]));
        assert_eq!(b["PeriodClaims"].as_array().unwrap().len(), 9);
    }
    drop(clients);
    drop(game);
    drop(auth);
    let mut boundaries = Vec::new();
    for case in source["Boundaries"].as_array().unwrap() {
        sql.query_drop("DELETE FROM cn100_documents").unwrap();
        sql.query_drop("DELETE FROM cn100_characters").unwrap();
        sql.query_drop("DELETE FROM cn100_accounts").unwrap();
        seed(&mut sql, &json!({"Initial":case["Before"]}));
        let account = case["Account"].as_str().unwrap();
        let before = snapshot(&mut sql);
        let owner = store.account_snapshot(account).unwrap();
        let row = &owner.characters[0];
        let mut cache = Some(store.load_journey_document().unwrap());
        let mut shown: Option<dof100_native_host::journey::JourneyView> =
            serde_json::from_value(case["PriorShown"].clone()).unwrap();
        let schedule = shown.as_ref().unwrap().schedule;
        let body = decode(&case["Body"]);
        let (event, slot) = claim_slot(&body);
        let before_doc = document(&before);
        let source_after_doc = document(&case["After"]);
        let new_mails = &source_after_doc.1["Mails"].as_array().unwrap()
            [before_doc.1["Mails"].as_array().unwrap().len()..];
        let now = new_mails.first().map_or_else(
            || case["Now"].as_i64().unwrap(),
            |m| m["CreatedAt"].as_i64().unwrap(),
        );
        let catalog = dof100_native_host::journey::NativeJourneyCatalog::pinned().unwrap();
        let dof100_native_host::journey::JourneyClaim::Commit(plan) = catalog
            .plan_claim(
                cache.as_ref().unwrap().document.as_ref(),
                row,
                &dof100_native_host::journey::JourneyClaimContext {
                    shown: shown.as_ref().unwrap(),
                    schedule,
                    event,
                    slot,
                    now,
                },
            )
            .unwrap()
        else {
            panic!("source accepted claim rejected")
        };
        let version = plan.document["Festivals"][account]["Journey"]["Version"]
            .as_i64()
            .unwrap();
        let saved = store
            .commit_journey(
                cache.as_ref().unwrap(),
                dof100_native_host::journey::JourneyChange {
                    document: plan.document,
                    shown: shown.clone(),
                    version,
                },
            )
            .unwrap();
        cache = Some(saved.document);
        let notifications = dof100_native_host::journey_rewards::committed_notifications(
            cache.as_ref().unwrap().document.as_ref().unwrap(),
            row,
            now,
            plan.points,
            plan.total,
            &plan.letters,
        )
        .unwrap();
        let fail = case["Index"].as_u64().unwrap() as usize;
        let mut successful = Vec::new();
        let mut failed = None;
        let mut attempts = Vec::new();
        let mut send = |packet: &dof100_native_host::town_entry::EntryPacket| {
            attempts.push(packet.opcode);
            if failed.is_some() {
                return Err(io::Error::other("retired native writer"));
            }
            let frame = publisher_frame(packet);
            if successful.len() == fail {
                failed = Some(frame);
                return Err(io::Error::other("exact native send fault"));
            }
            successful.push(frame);
            Ok(())
        };
        let mut outcome = dof100_native_host::journey_rewards::publish_claim_prefix(
            notifications,
            &body,
            true,
            &mut send,
        );
        if outcome.is_ok() {
            shown = None;
            let projection = catalog
                .projection(
                    cache.as_ref().unwrap().document.as_ref(),
                    row,
                    now,
                    schedule,
                    0,
                )
                .unwrap();
            let prepared = store
                .commit_journey_projection(cache.as_ref().unwrap(), projection)
                .unwrap();
            outcome = prepared.publish(&mut cache, &mut shown, &mut send);
        }
        assert!(outcome.is_err());
        assert_eq!(successful.len(), case["Frames"].as_array().unwrap().len());
        for (a, b) in successful.iter().zip(case["Frames"].as_array().unwrap()) {
            compare_frame(a, b);
        }
        let failed = failed.unwrap();
        compare_frame(&failed, &case["FailedFrame"]);
        if case["AlarmCaught"] == true {
            assert_eq!(attempts, [99, 680]);
        }
        assert_eq!(serde_json::to_value(&shown).unwrap(), case["AfterShown"]);
        let after = snapshot(&mut sql);
        assert_eq!(
            document(&after),
            source_after_doc,
            "exact durable reward despite failed send"
        );
        assert_eq!(cache.unwrap().revision, document(&after).0);
        for key in ["Revision", "Globals", "Accounts", "Characters"] {
            assert_eq!(before[key], after[key]);
        }
        boundaries.push(json!({"Account":account,"Index":fail,"Attempts":attempts,"Frames":successful.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"FailedFrame":STANDARD.encode(failed),"Before":before,"After":after,"AfterShown":shown}));
    }
    assert_eq!(boundaries.len(), 10);
    std::fs::write(std::env::var("RUST_JOURNEY_CLAIM_MATRIX_EVIDENCE").unwrap(),serde_json::to_vec(&json!({"Cases":evidence,"Boundaries":boundaries,"Successes":successes,"Failures":failures})).unwrap()).unwrap();
    println!(
        "NATIVE_JOURNEY_CLAIM_MATRIX_PASS cases=314 boundaries=10 success=235 rejected=69 SQL=actual TCP=actual"
    );
}
