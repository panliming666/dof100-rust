use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    weekly_attendance::{self, WeekClock},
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
    fn encode(&mut self, opcode: u16, body: &[u8]) -> Vec<u8> {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        packet
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let packet = self.encode(opcode, body);
        self.stream.write_all(&packet).unwrap();
    }
    fn send_many(&mut self, requests: &[(u16, &[u8])]) {
        let packets: Vec<_> = requests
            .iter()
            .flat_map(|(op, b)| self.encode(*op, b))
            .collect();
        self.stream.write_all(&packets).unwrap();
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

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn card(s: &Value, owner: &str) -> Value {
    let doc = s["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    let payload: Value = serde_json::from_str(doc["Raw"].as_str().unwrap()).unwrap();
    payload["Festivals"][owner]["Weekly03"].clone()
}
fn scope(frames: &[Vec<u8>]) -> Vec<Vec<u8>> {
    frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 99 | 1084 | 488) || f[0] == 1 && op(f) == 681)
        .cloned()
        .collect()
}
fn compare_scope(frames: &[Vec<u8>], e: &Value, name: &str) -> Vec<String> {
    let a = scope(frames);
    let expected = e["Frames"].as_array().unwrap();
    assert_eq!(
        a.len(),
        expected.len(),
        "{name} frames: {:?}",
        a.iter().map(|f| op(f)).collect::<Vec<_>>()
    );
    for (f, w) in a.iter().zip(expected) {
        compare_frame(f, w)
    }
    a.iter().map(|f| STANDARD.encode(f)).collect()
}
fn select(c: &mut Client, slot: u16) {
    assert!(
        c.exchange(4, &slot.to_le_bytes())
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
}
fn case(c: &mut Client, sql: &mut Conn, source: &Value, name: &str) -> Value {
    let e = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Name"] == name)
        .unwrap();
    let owner = e["Account"].as_str().unwrap();
    let before = snapshot(sql);
    if e["Fault"] == true {
        sql.query_drop("CREATE TRIGGER stamp_save_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.save.Weekly03.Claimed')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.save.Weekly03.Claimed')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual total save failure'; END IF; END").unwrap();
    }
    let frames = c.exchange(681, &decode(&e["Body"]));
    let after = snapshot(sql);
    if e["Fault"] == true {
        sql.query_drop("DROP TRIGGER stamp_save_fault").unwrap();
    }
    assert_eq!(
        card(&before, owner),
        card(&e["Before"], owner),
        "{name} before"
    );
    assert_eq!(
        card(&after, owner),
        card(&e["After"], owner),
        "{name} after"
    );
    let frames = compare_scope(&frames, e, name);
    json!({"Name":name,"Account":owner,"Before":before,"After":after,"Frames":frames,"Grants":e["Grants"]})
}
fn session<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["Label"] == label)
        .unwrap()
}
#[test]
#[ignore = "actual pinned source TCP and MySQL weekly attendance page only, Actions only"]
fn source_weekly_attendance_total() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_WEEKLY_ATTENDANCE_TOTAL_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_WEEKLY_ATTENDANCE_TOTAL_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_weekly_attendance_total_rust_")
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
    let now = source["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_WEEKLY_ATTENDANCE_TOTAL_EVIDENCE").unwrap())
            .with_file_name("weekly-settings.json");
    std::fs::write(&config_path, source["Settings"].to_string()).unwrap();
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let mut cases = Vec::new();
    let mut boundaries = Vec::new();
    // Exercise the same SQL stage and production publication functions with a
    // deterministic transport write failure at each source frame.
    for (index, e) in source["Boundaries"].as_array().unwrap().iter().enumerate() {
        let owner = e["Account"].as_str().unwrap();
        let before = snapshot(&mut sql);
        let roster = store.characters(owner).unwrap();
        let row = &roster[0];
        let mut cache = store.load_journey_document().unwrap();
        let mut clock = WeekClock::new(row.id);
        let day = source["Day"].as_i64().unwrap() as i32;
        clock.stamp_week = source["Week"].as_i64().unwrap() as i32;
        let plan = weekly_attendance::plan_total(
            cache.document.as_ref(),
            row,
            &roster,
            day,
            Some(day - 14),
            (now / 1000) as i64,
        )
        .unwrap();
        let stamp =
            weekly_attendance::commit_stamp(&store, &mut cache, plan, row, (now / 1000) as i64)
                .unwrap();
        assert!(stamp.ok);
        let mut frames = Vec::new();
        let mut failed = Vec::new();
        let mut send = |packet: &dof100_native_host::town_entry::EntryPacket| {
            if !failed.is_empty() {
                return Err(io::Error::other("retired transport"));
            }
            let frame = publisher_frame(packet);
            if frames.len() == index {
                failed = frame;
                return Err(io::Error::other("exact stamp send fault"));
            }
            frames.push(frame);
            Ok(())
        };
        let r = (|| -> io::Result<()> {
            let current = stamp.publish_prefix(&mut send)?;
            if current {
                let p = weekly_attendance::plan(
                    cache.document.as_ref(),
                    row,
                    &roster,
                    day,
                    Some(day - 14),
                    clock.stamp_week,
                )
                .unwrap()
                .unwrap();
                let p = weekly_attendance::commit_projection(&store, &mut cache, p).unwrap();
                weekly_attendance::publish(p, &mut clock, &mut send)?;
            }
            stamp.publish_finish_for(681, &body(), current, &mut send)
        })();
        assert!(r.is_err());
        compare_frame(&failed, &e["FailedFrame"]);
        assert_eq!(frames.len(), index);
        for (f, w) in frames.iter().zip(e["Frames"].as_array().unwrap()) {
            compare_frame(f, w)
        }
        let after = snapshot(&mut sql);
        assert_eq!(card(&before, owner), card(&e["Before"], owner));
        assert_eq!(card(&after, owner), card(&e["After"], owner));
        boundaries.push(json!({"Account":owner,"Index":index,"Before":before,"After":after,"Frames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"FailedFrame":STANDARD.encode(failed),"Grants":2}));
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(config_path.clone()),
    )
    .unwrap();
    // Source and native may assign different IDs globally due independent
    // boundary test ordering; compare each actual row's mail properties and
    // card receipts, and assert unique monotonic IDs in each fixture.
    let duplicate;
    {
        let mut c = connect(auth_address, address, session(&source, "three"));
        let early = scope(&c.exchange(681, &body()));
        assert_eq!(early.len(), 1);
        assert_eq!(early[0][16], 0);
        select(&mut c, 0);
        {
            let mut d = connect(auth_address, address, session(&source, "duplicate"));
            let before = snapshot(&mut sql);
            d.send_many(&[(4, &[0, 0]), (1107, &[0; 13]), (681, &body())]);
            let mut end = [0];
            match d.stream.read(&mut end) {
                Ok(0) => {}
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                other => panic!("duplicate queued activity must retire: {other:?}"),
            }
            let after = snapshot(&mut sql);
            assert_eq!(before, after);
            duplicate = json!({"Account":"three","Before":before,"After":after,"Frames":[]});
        }

        for name in ["third", "repeat"] {
            cases.push(case(&mut c, &mut sql, &source, name));
        }
        c.exchange(7, &[]);
        select(&mut c, 1);
        cases.push(case(&mut c, &mut sql, &source, "other-role-repeat"));
        c.exchange(7, &[]);
    }
    for (label, names) in [
        ("both", vec!["both", "both-repeat"]),
        ("six", vec!["six", "six-repeat"]),
        ("low", vec!["low"]),
        ("short", vec!["short"]),
        ("past", vec!["past"]),
        ("future", vec!["future"]),
        (
            "save",
            vec![
                "bad-length-4",
                "bad-length-8",
                "bad-length-12",
                "bad-length-20",
                "bad-length-44",
                "bad-length-45",
                "bad-action",
                "bad-trailing",
                "sql-failure",
                "sql-retry",
                "outside-town",
            ],
        ),
    ] {
        let mut c = connect(auth_address, address, session(&source, label));
        select(&mut c, 0);
        for name in names {
            if name == "outside-town" {
                c.exchange(16, &[3, 0, 0, 0, 0]);
            }
            cases.push(case(&mut c, &mut sql, &source, name));
        }
        c.exchange(7, &[]);
    }
    let reset;
    {
        let mut c = connect(auth_address, address, session(&source, "reset"));
        select(&mut c, 0);
        let before = snapshot(&mut sql);
        sql.query_drop("CREATE TRIGGER stamp_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.reset.Weekly03.Claimed')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.reset.Weekly03.Claimed')) THEN DO SLEEP(2); END IF; END").unwrap();
        c.send(681, &body());
        let mut blocked = false;
        for _ in 0..150 {
            let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
            if count.unwrap_or(0) > 0 {
                blocked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(blocked, "real stamp save delay");
        let socket = socket2::Socket::from(c.stream);
        socket.set_linger(Some(Duration::ZERO)).unwrap();
        drop(socket);
        std::thread::sleep(Duration::from_secs(3));
        sql.query_drop("DROP TRIGGER stamp_delay").unwrap();
        let after = snapshot(&mut sql);
        assert_eq!(
            card(&after, "reset"),
            card(&source["Reset"]["After"], "reset")
        );
        reset = json!({"Account":"reset","Before":before,"After":after,"Blocked":true,"First":99,"Grants":2});
    }
    {
        let mut c = connect(auth_address, address, session(&source, "reconnect-reset"));
        select(&mut c, 0);
        cases.push(case(&mut c, &mut sql, &source, "reconnect-repeat"));
        c.exchange(7, &[]);
    }
    for index in 0..5 {
        let name = format!("reconnect-fault{index}");
        let mut c = connect(auth_address, address, session(&source, &name));
        select(&mut c, 0);
        cases.push(case(&mut c, &mut sql, &source, &name));
        c.exchange(7, &[]);
    }
    let race;
    {
        let mut a = connect(auth_address, address, session(&source, "race0"));
        select(&mut a, 0);
        let mut b = connect(auth_address, address, session(&source, "race1"));
        select(&mut b, 1);
        let before = snapshot(&mut sql);
        let (ra, rb) = std::thread::scope(|s| {
            let ra = s.spawn(|| scope(&a.exchange(681, &body())));
            let rb = s.spawn(|| scope(&b.exchange(681, &body())));
            (ra.join().unwrap(), rb.join().unwrap())
        });
        let after = snapshot(&mut sql);
        let replies = [ra, rb];
        let winners: Vec<_> = replies
            .iter()
            .enumerate()
            .filter(|(_, fs)| fs.iter().any(|f| f[0] == 1 && op(f) == 681 && f[16] == 1))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(winners.len(), 1);
        let winner = winners[0];
        race = json!({"Account":"race","Before":before,"After":after,"Winner":winner,"Grants":2,"Frames":replies.iter().map(|fs|fs.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()).collect::<Vec<_>>()});
        a.exchange(7, &[]);
        b.exchange(7, &[]);
    }
    drop(game);
    std::fs::write(&config_path, source["Closed"].to_string()).unwrap();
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
    let mut c = connect(auth_address, address, session(&source, "closed"));
    select(&mut c, 0);
    cases.push(case(&mut c, &mut sql, &source, "closed"));
    c.exchange(7, &[]);
    drop(c);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 29);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Boundaries":boundaries,"Reset":reset,"Race":race,"Duplicate":duplicate});
    std::fs::write(
        std::env::var("RUST_WEEKLY_ATTENDANCE_TOTAL_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!(
        "NATIVE_WEEKLY_ATTENDANCE_TOTAL_PASS cases=29 boundaries=5 reset=1 race=1 duplicate=1"
    );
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

fn body() -> Vec<u8> {
    [2208u32.to_le_bytes().as_slice(), &[0; 12]].concat()
}
