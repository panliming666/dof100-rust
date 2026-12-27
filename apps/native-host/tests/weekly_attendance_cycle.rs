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
    eprintln!("rollover connect {}", source["Label"]);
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
    let Some(at) = frames.iter().position(|f| f[0] == 0 && op(f) == 1084) else {
        return Vec::new();
    };
    let mut out = vec![frames[at].clone()];
    if let Some(f) = frames.get(at + 1).filter(|f| f[0] == 0 && op(f) == 488) {
        out.push(f.clone())
    }
    out
}
fn scope_compare(frames: &[Vec<u8>], e: &Value, name: &str) -> Vec<String> {
    let a = scope(frames);
    let expected = e["Frames"].as_array().unwrap();
    assert_eq!(a.len(), expected.len(), "{name} page/hint count");
    for (f, w) in a.iter().zip(expected) {
        compare_frame(f, w)
    }
    a.iter().map(|f| STANDARD.encode(f)).collect()
}
fn fault(sql: &mut Conn, owner: &str, delay: bool) {
    assert!(owner.bytes().all(|b| b.is_ascii_lowercase()));
    sql.query_drop(format!("CREATE TRIGGER roll_guard BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.{owner}.Weekly03.Week')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.{owner}.Weekly03.Week')) THEN {} END IF; END",if delay{"DO SLEEP(2);"}else{"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual rollover save failure';"})).unwrap();
}
fn select(c: &mut Client, slot: u16) {
    eprintln!("rollover select slot {slot}");
    assert!(
        c.exchange(4, &slot.to_le_bytes())
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
}
fn session<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["Label"] == label)
        .unwrap()
}
fn case(c: &mut Client, sql: &mut Conn, source: &Value, name: &str) -> Value {
    eprintln!("rollover case {name}");
    let e = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Name"] == name)
        .unwrap();
    let owner = e["Account"].as_str().unwrap();
    let opcode = e["Opcode"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    if e["Fault"] == true {
        fault(sql, owner, false);
    }
    let frames = c.exchange(opcode, &decode(&e["Body"]));
    let after = snapshot(sql);
    if e["Fault"] == true {
        sql.query_drop("DROP TRIGGER roll_guard").unwrap();
    }
    if opcode == 4 {
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
    }
    assert_eq!(
        card(&before, owner),
        card(&e["Before"], owner),
        "{name} before book"
    );
    assert_eq!(
        card(&after, owner),
        card(&e["After"], owner),
        "{name} after book"
    );
    let a = scope_compare(&frames, e, name);
    json!({"Name":name,"Account":owner,"Before":before,"After":after,"Frames":a})
}
#[test]
#[ignore = "actual pinned source TCP/MySQL A037 supported cycle routes; known cross-day C42 adventure dependency is separately red; Actions only"]
fn source_weekly_attendance_cycle() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_WEEKLY_ATTENDANCE_CYCLE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_WEEKLY_ATTENDANCE_CYCLE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_weekly_attendance_cycle_rust_")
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
        std::path::PathBuf::from(std::env::var("RUST_WEEKLY_ATTENDANCE_CYCLE_EVIDENCE").unwrap())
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

    let mut cases = Vec::new();
    const DAY_MS: u64 = 86400 * 1000;
    let set_days = |days: i32| {
        clock.0.store(
            (now as i64 + i64::from(days) * DAY_MS as i64) as u64,
            Ordering::SeqCst,
        )
    };
    {
        let age = source["SameAge"].as_i64().unwrap() as i32;
        set_days(-age);
        let mut c = connect(auth_address, address, session(&source, "same"));
        select(&mut c, 0);
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "same-week-day"));
        cases.push(case(&mut c, &mut sql, &source, "same-week-repeat"));
        c.exchange(7, &[]);
    }
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "next"));
        select(&mut c, 0);
        set_days(0);
        for name in ["short-heartbeat", "week", "week-repeat"] {
            cases.push(case(&mut c, &mut sql, &source, name));
        }
        c.exchange(7, &[]);
        cases.push(case(&mut c, &mut sql, &source, "other-character-reselect"));
        c.exchange(7, &[]);
    }
    {
        set_days(-21);
        let mut c = connect(auth_address, address, session(&source, "multi"));
        select(&mut c, 0);
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "multi-week"));
        c.exchange(7, &[]);
    }
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "under"));
        select(&mut c, 0);
        set_days(0);
        for name in ["underage-rollover", "underage-repeat"] {
            cases.push(case(&mut c, &mut sql, &source, name));
        }
        c.exchange(7, &[]);
    }
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "future"));
        select(&mut c, 0);
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "future-book"));
        c.exchange(7, &[]);
        set_days(7);
        select(&mut c, 0);
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "future-clock"));
        c.exchange(7, &[]);
    }
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "phase"));
        select(&mut c, 0);
        c.exchange(1715, &[]);
        c.exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
        c.exchange(35, &[194, 1, 74, 1, 2, 0, 0]);
        c.exchange(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
        assert!(
            c.exchange(16, &[3, 0, 0, 0, 0])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 16 && f[16] == 1)
        );
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "dungeon-select-pulse"));
        assert!(
            c.exchange(37, &[])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 37 && f[16] == 1)
        );
        for name in ["dungeon-pulse", "return-roster", "reselect-town"] {
            cases.push(case(&mut c, &mut sql, &source, name));
        }
        c.exchange(7, &[]);
    }
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "failure"));
        select(&mut c, 0);
        set_days(0);
        cases.push(case(&mut c, &mut sql, &source, "sql-failure"));
        cases.push(case(&mut c, &mut sql, &source, "same-day-no-retry"));
        c.exchange(7, &[]);
        cases.push(case(&mut c, &mut sql, &source, "reselect-retry"));
        c.exchange(7, &[]);
    }
    let reset;
    {
        set_days(-7);
        let mut c = connect(auth_address, address, session(&source, "reset"));
        select(&mut c, 0);
        set_days(0);
        let before = snapshot(&mut sql);
        fault(&mut sql, "reset", true);
        c.send(1715, &[0; 16]);
        let ack = c.frame();
        compare_frame(&ack, &source["Reset"]["Ack"]);
        let mut blocked = false;
        for _ in 0..150 {
            let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
            if count.unwrap_or(0) > 0 {
                blocked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(blocked, "actual rollover SQL delay");
        let socket = socket2::Socket::from(c.stream);
        socket.set_linger(Some(Duration::ZERO)).unwrap();
        drop(socket);
        std::thread::sleep(Duration::from_secs(3));
        sql.query_drop("DROP TRIGGER roll_guard").unwrap();
        let after = snapshot(&mut sql);
        assert_eq!(
            card(&before, "reset"),
            card(&source["Reset"]["Before"], "reset")
        );
        assert_eq!(
            card(&after, "reset"),
            card(&source["Reset"]["After"], "reset")
        );
        reset = json!({"Account":"reset","Before":before,"After":after,"Blocked":true,"First":1084,"Ack":STANDARD.encode(ack)});
    }
    {
        let mut c = connect(auth_address, address, session(&source, "reset-reconnect"));
        cases.push(case(&mut c, &mut sql, &source, "reset-reconnect"));
        c.exchange(7, &[]);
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
    set_days(-7);
    let mut c = connect(auth_address, address, session(&source, "closed"));
    select(&mut c, 0);
    set_days(0);
    cases.push(case(&mut c, &mut sql, &source, "closed-week"));
    c.exchange(7, &[]);
    drop(c);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 20);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Reset":reset});
    std::fs::write(
        std::env::var("RUST_WEEKLY_ATTENDANCE_CYCLE_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_WEEKLY_ATTENDANCE_CYCLE_PASS cases=20 reset=1");
}
