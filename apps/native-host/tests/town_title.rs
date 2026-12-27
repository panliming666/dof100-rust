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
        atomic::{AtomicI64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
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

struct Clock {
    wall: u64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.wall)
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
impl Clock {
    fn age(&self, base: i64, elapsed: i64) {
        self.tick.store(base + elapsed, Ordering::SeqCst)
    }
    fn now(&self) -> i64 {
        self.tick.load(Ordering::SeqCst)
    }
}
fn role(s: &Value, id: i64) -> Value {
    s["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<Value>(v.as_str().unwrap()).unwrap())
        .find(|r| r["Id"] == id)
        .unwrap()
}
fn state(s: &Value, id: i64) -> Value {
    serde_json::from_str(role(s, id)["StateJson"].as_str().unwrap()).unwrap()
}
fn fact(s: &Value, id: i64) -> i64 {
    state(s, id)["title_actions"]["6595"].as_i64().unwrap_or(0)
}
fn held(s: &Value, id: i64) -> i64 {
    state(s, id)["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == 26704)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn ack(frames: &[Vec<u8>], opcode: u16) {
    let f = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == opcode)
        .unwrap();
    assert_eq!(f[16], 1)
}
fn town(c: &mut Client, slot: u16) {
    ack(&c.exchange(4, &slot.to_le_bytes()), 4);
    c.exchange(1715, &[]);
    c.exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
    c.exchange(35, &[194, 1, 74, 1, 2, 0, 0]);
    c.exchange(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
}
fn fault(sql: &mut Conn) {
    sql.query_drop("CREATE TRIGGER title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual title save failure'").unwrap();
}
fn compare(actual: &[Vec<u8>], expected: &Value, ops: &[u16]) -> Vec<String> {
    let actual: Vec<_> = actual.iter().filter(|f| ops.contains(&op(f))).collect();
    let expect = expected.as_array().unwrap();
    assert_eq!(
        actual.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expect.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    for (f, e) in actual.iter().zip(expect) {
        compare_frame(f, e)
    }
    actual.iter().map(|f| STANDARD.encode(f)).collect()
}
struct Fixture<'a> {
    sql: &'a mut Conn,
    source: &'a Value,
    clock: &'a Clock,
    base: i64,
    cases: Vec<Value>,
    claims: Vec<Value>,
}
impl Fixture<'_> {
    fn probe(&mut self, c: &mut Client, name: &str) {
        let e = self.source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["Name"] == name)
            .unwrap();
        let id = e["Role"].as_i64().unwrap();
        if let Some(elapsed) = e["Elapsed"].as_i64() {
            self.clock.age(self.base, elapsed)
        }
        let before = snapshot(self.sql);
        assert_eq!(fact(&before, id), fact(&e["Before"], id), "{name} before");
        if e["Fault"] == true {
            fault(self.sql)
        }
        let frames = c.exchange(469, &[]);
        let after = snapshot(self.sql);
        if e["Fault"] == true {
            self.sql.query_drop("DROP TRIGGER title_fault").unwrap()
        }
        assert_eq!(fact(&after, id), fact(&e["After"], id), "{name} after");
        let scoped = compare(&frames, &e["Frames"], &[561, 488]);
        self.cases.push(json!({"Name":name,"Role":id,"Before":before,"After":after,"Frames":scoped,"Elapsed":e["Elapsed"],"Fault":e["Fault"]}))
    }
    fn claim(&mut self, c: &mut Client, name: &str) {
        let e = self.source["Claims"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["Name"] == name)
            .unwrap();
        let id = e["Role"].as_i64().unwrap();
        let op = e["Opcode"].as_u64().unwrap() as u16;
        let before = snapshot(self.sql);
        if e["Fault"] == true {
            fault(self.sql)
        }
        let frames = c.exchange(op, &[0, 0, 195, 25, 0, 0]);
        let after = snapshot(self.sql);
        if e["Fault"] == true {
            self.sql.query_drop("DROP TRIGGER title_fault").unwrap()
        }
        assert_eq!(
            held(&after, id) - held(&before, id),
            held(&e["After"], id) - held(&e["Before"], id),
            "{name} award"
        );
        assert_eq!(
            state(&after, id)["completed_quests"],
            state(&e["After"], id)["completed_quests"],
            "{name} completion"
        );
        assert_eq!(
            state(&after, id)["accepted_quests"],
            state(&e["After"], id)["accepted_quests"],
            "{name} accepted"
        );
        let scoped = compare(&frames, &e["Frames"], &[31, 34, 14, 561, 342, 21, 345]);
        self.claims.push(json!({"Name":name,"Role":id,"Before":before,"After":after,"Frames":scoped,"Opcode":op,"Ok":e["Ok"],"Fault":e["Fault"]}))
    }
    fn select(&mut self, c: &mut Client, slot: u16) {
        town(c, slot);
        self.base = self.clock.now()
    }
}
#[test]
#[ignore = "requires original source and isolated loopback MySQL"]
fn source_town_title() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_TITLE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_TOWN_TITLE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_title_rust_")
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
    let clock = Arc::new(Clock {
        wall: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        tick: AtomicI64::new(1_000_000),
    });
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
        None,
    )
    .unwrap();

    let mut fixture = Fixture {
        sql: &mut sql,
        source: &source,
        clock: &clock,
        base: clock.now(),
        cases: Vec::new(),
        claims: Vec::new(),
    };
    let mut c = connect(auth_address, address, &source["Sessions"][0]);
    fixture.select(&mut c, 0);
    fixture.claim(&mut c, "premature");
    fixture.probe(&mut c, "below");
    fixture.probe(&mut c, "save-fail");
    fixture.probe(&mut c, "retry");
    fixture.probe(&mut c, "duplicate");
    fixture.claim(&mut c, "claim-save-fail");
    fixture.claim(&mut c, "claim");
    fixture.claim(&mut c, "claim-duplicate");
    c.exchange(7, &[]);
    fixture.select(&mut c, 1);
    fixture.probe(&mut c, "other-role-fresh");
    ack(&c.exchange(16, &[3, 0, 0, 0, 0]), 16);
    ack(&c.exchange(37, &[]), 37);
    ack(&c.exchange(42, &[]), 42);
    fixture.base = clock.now();
    fixture.probe(&mut c, "return-fresh");
    fixture.probe(&mut c, "no-accepted");
    fixture.claim(&mut c, "accept-earned");
    fixture.claim(&mut c, "claim-earned");
    c.exchange(7, &[]);
    fixture.select(&mut c, 2);
    fixture.probe(&mut c, "low-level");
    fixture.claim(&mut c, "low-level-accept");
    c.exchange(7, &[]);
    fixture.select(&mut c, 3);
    fixture.probe(&mut c, "completed");
    fixture.claim(&mut c, "completed-accept");
    c.exchange(7, &[]);
    fixture.select(&mut c, 4);
    fixture.probe(&mut c, "already-earned");
    fixture.claim(&mut c, "cap-accept");
    fixture.claim(&mut c, "cap-claim");
    c.exchange(7, &[]);
    fixture.select(&mut c, 5);
    fixture.probe(&mut c, "before-disconnect");
    drop(c);
    std::thread::sleep(Duration::from_millis(500));
    let mut retry = connect(auth_address, address, &source["Sessions"][1]);
    fixture.select(&mut retry, 5);
    fixture.probe(&mut retry, "reconnect-fresh");
    clock.age(fixture.base, 18_000_000);
    let id = source["Reset"]["Role"].as_i64().unwrap();
    let before = snapshot(fixture.sql);
    let old = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.title_actions.\"6595\"') AS CHAR)";
    let next = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.title_actions.\"6595\"') AS CHAR)";
    fixture.sql.query_drop(format!("CREATE TRIGGER title_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN DO SLEEP(2); END IF; END")).unwrap();
    retry.send(469, &[]);
    let mut blocked = false;
    for _ in 0..150 {
        let count:Option<u64>=fixture.sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
        if count.unwrap_or(0) > 0 {
            blocked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(blocked, "real title persistence delay");
    let socket = socket2::Socket::from(retry.stream);
    socket.set_linger(Some(Duration::ZERO)).unwrap();
    drop(socket);
    std::thread::sleep(Duration::from_secs(3));
    fixture.sql.query_drop("DROP TRIGGER title_delay").unwrap();
    let after = snapshot(fixture.sql);
    assert_eq!((fact(&before, id), fact(&after, id)), (0, 1));
    let mut c = connect(auth_address, address, &source["Sessions"][2]);
    fixture.select(&mut c, 5);
    fixture.probe(&mut c, "after-rst");
    c.exchange(7, &[]);
    drop(c);
    drop(game);
    drop(auth);
    assert_eq!(fixture.cases.len(), 13);
    assert_eq!(fixture.claims.len(), 10);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":fixture.cases,"Claims":fixture.claims,"Reset":{"Before":before,"After":after,"Role":id,"Blocked":blocked}});
    std::fs::write(
        std::env::var("RUST_TOWN_TITLE_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_TITLE_PASS cases=13 claims=10 reset=1");
}
