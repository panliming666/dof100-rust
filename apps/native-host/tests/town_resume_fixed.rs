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
fn select(c: &mut Client, slot: u16) -> Vec<u8> {
    let frames = c.exchange(4, &slot.to_le_bytes());
    assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
    let mut favor = frames.into_iter().filter(|f| f[0] == 0 && op(f) == 733);
    let frame = favor.next().expect("every actual C4 sends N733");
    assert!(favor.next().is_none());
    frame
}
fn session<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Label"] == label)
        .unwrap()
}

fn scope(f: &[Vec<u8>]) -> Vec<Vec<u8>> {
    f.iter()
        .filter(|f| matches!(op(f), 23 | 24))
        .cloned()
        .collect()
}
fn compare(frames: &[Vec<u8>], want: &Value, label: &str) {
    let wanted = want.as_array().unwrap();
    assert_eq!(frames.len(), wanted.len(), "{label} frames");
    for (f, w) in frames.iter().zip(wanted) {
        compare_frame(f, w);
    }
}
fn enc(frames: &[Vec<u8>]) -> Vec<String> {
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}
fn pool(p: &Value, owner: &str) -> Value {
    let g: Value = serde_json::from_str(p["Globals"].as_str().unwrap()).unwrap();
    g["AccountFixedMaterials"][owner].clone()
}
fn character(p: &Value, id: u16) -> CharacterRecord {
    p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
}
fn external_fixed_write(sql: &mut Conn, owner: &str, delta: i64) {
    let before = snapshot(sql);
    let revision = before["Revision"].as_i64().unwrap();
    let old_raw = before["Globals"].as_str().unwrap();
    let mut globals: Value = serde_json::from_str(old_raw).unwrap();
    let p = &mut globals["AccountFixedMaterials"][owner];
    let amount = p["Counts"][0].as_i64().unwrap() + delta;
    assert!((0..=i64::from(i32::MAX)).contains(&amount));
    p["Counts"][0] = json!(amount);
    p["Revision"] = json!(p["Revision"].as_i64().unwrap() + 1);
    // Isolated test-only external change. Source independently performs the
    // original sibling credit/debit bytes; this seeds exactly that witnessed
    // global version change without adding a new native gift/debit path.
    sql.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:next_raw WHERE singleton=1 AND revision=:old AND globals_json=:old_raw",
        params!{"next"=>revision+1,"next_raw"=>globals.to_string(),"old"=>revision,"old_raw"=>old_raw}).unwrap();
    assert_eq!(sql.affected_rows(), 1);
    assert_eq!(snapshot(sql)["Characters"], before["Characters"]);
}
fn trigger(sql: &mut Conn, id: u16, delay: bool) {
    let f = |side: &str| {
        format!(
            "JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.last_public_town')"
        )
    };
    sql.query_drop(format!("CREATE TRIGGER fixed_resume_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({}<=>{}) THEN {} END IF; END",f("NEW"),f("OLD"),if delay{"DO SLEEP(2);"}else{"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual town resume save failure';"})).unwrap();
}
fn mv(c: &mut Client, sql: &mut Conn, e: &Value) -> Value {
    let name = e["Name"].as_str().unwrap();
    eprintln!("fixed resume {name}");
    let id = e["Role"].as_u64().unwrap() as u16;
    let before = snapshot(sql);
    if e["Fault"] == true {
        trigger(sql, id, false);
    }
    let f = scope(&c.exchange(36, &decode(&e["Body"])));
    if e["Fault"] == true {
        sql.query_drop("DROP TRIGGER fixed_resume_fault").unwrap();
    }
    let after = snapshot(sql);
    compare(&f, &e["Frames"], name);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        i64::from(e["Saved"] == true),
        "{name} physical revision"
    );
    let actual = character(&after, id).state().unwrap();
    let want = character(&e["After"], id).state().unwrap();
    assert_eq!(
        actual["last_public_town"], want["last_public_town"],
        "{name} physical public resume"
    );
    json!({"Account":e["Account"],"Name":name,"Role":id,"Body":e["Body"],"Saved":e["Saved"],"Fault":e["Fault"],"Before":before,"After":after,"Frames":enc(&f)})
}
#[test]
#[ignore = "actual original positive-pool C36 and stale hidden authority, Actions only"]
fn source_town_resume_fixed() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_RESUME_FIXED_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_TOWN_RESUME_FIXED_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_resume_fixed_rust_")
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
    clock.0.store(now, Ordering::SeqCst);
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_TOWN_RESUME_FIXED_EVIDENCE").unwrap())
            .with_file_name("resume-fixed-settings.json");
    std::fs::write(&config_path, source["Settings"].to_string()).unwrap();
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_addr = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
        Some(config_path),
    )
    .unwrap();
    let mut cases = Vec::new();
    let mut mutations = Vec::new();
    let mut cargo_cases = Vec::new();
    for owner in [
        "current", "changed", "aba", "fault", "own", "ownzero", "ownfault", "ownstale", "ownaba",
    ] {
        let mut c = connect(auth_addr, game_addr, session(&source, owner));
        select(&mut c, 0);
        let entries: Vec<_> = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["Account"] == owner)
            .collect();
        let id = entries[0]["Role"].as_u64().unwrap() as u16;
        if matches!(owner, "changed" | "aba" | "ownstale") {
            mutations.push(external_mutation(&mut c, &mut sql, &source, owner));
        }
        if owner.starts_with("own") {
            let cargo = source["CargoCases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["Account"] == owner)
                .unwrap();
            let before = snapshot(&mut sql);
            if cargo["Fault"] == true {
                sql.query_drop("CREATE TRIGGER cargo_fixed_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual C306 rollback'").unwrap();
            }
            let frames = c.exchange(306, &[]);
            if cargo["Fault"] == true {
                sql.query_drop("DROP TRIGGER cargo_fixed_fault").unwrap();
            }
            let after = snapshot(&mut sql);
            compare(&frames, &cargo["Frames"], owner);
            assert_eq!(pool(&after, owner), pool(&cargo["After"], owner));
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                i64::from(cargo["Success"] == true)
            );
            cargo_cases.push(json!({"Account":owner,"Role":id,"Success":cargo["Success"],"Fault":cargo["Fault"],"Before":before,"After":after,"Frames":enc(&frames)}));
            if owner == "ownaba" {
                mutations.push(external_mutation(&mut c, &mut sql, &source, owner));
            }
        }
        cases.push(mv(&mut c, &mut sql, entries[0]));
        let before = snapshot(&mut sql);
        c.exchange(7, &[]);
        let after = snapshot(&mut sql);
        let e = source["Mutations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["Account"] == owner && e["C7"] == true)
            .unwrap();
        assert_eq!(
            character(&after, id).state().unwrap()["last_public_town"],
            character(&e["After"], id).state().unwrap()["last_public_town"],
            "{owner} C7"
        );
        mutations.push(
            json!({"Account":owner,"C7":true,"Before":before,"After":after,"Retry":e["Retry"]}),
        );
        select(&mut c, 0);
        cases.push(mv(&mut c, &mut sql, entries[1]));
        c.exchange(7, &[]);
    }
    let e = &source["Reset"];
    let mut c = connect(auth_addr, game_addr, session(&source, "reset"));
    select(&mut c, 0);
    let id = e["Role"].as_u64().unwrap() as u16;
    let before = snapshot(&mut sql);
    trigger(&mut sql, id, true);
    c.send(36, &decode(&e["Body"]));
    let mut blocked = false;
    for _ in 0..150 {
        let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
        if count.unwrap_or(0) > 0 {
            blocked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(blocked);
    let sock = socket2::Socket::from(c.stream);
    sock.set_linger(Some(Duration::ZERO)).unwrap();
    drop(sock);
    std::thread::sleep(Duration::from_secs(3));
    sql.query_drop("DROP TRIGGER fixed_resume_fault").unwrap();
    let after = snapshot(&mut sql);
    let mut back = connect(auth_addr, game_addr, session(&source, "reconnect"));
    select(&mut back, 0);
    let reconnect = snapshot(&mut sql);
    let frames = scope(&back.exchange(36, &decode(&e["Body"])));
    compare(&frames, &e["Frames"], "RST reconnect");
    back.exchange(7, &[]);
    let reset = json!({"Role":id,"Body":e["Body"],"Before":before,"After":after,"Reconnect":reconnect,"Frames":enc(&frames),"Blocked":blocked});
    let mut offline_cases = Vec::new();
    let mut offline_mutation = None;
    for e in source["OfflineCases"].as_array().unwrap() {
        let owner = e["Account"].as_str().unwrap();
        let id = e["Role"].as_u64().unwrap() as u16;
        let mut c = connect(auth_addr, game_addr, session(&source, owner));
        select(&mut c, 0);
        let frames = scope(&c.exchange(36, &decode(&source["Cases"][0]["Body"])));
        compare(&frames, &e["Scene"], owner);
        if owner == "offaba" {
            offline_mutation = Some(external_mutation(&mut c, &mut sql, &source, owner));
        }
        let before_walk = snapshot(&mut sql);
        let motion = c.exchange(35, &decode(&e["Body"]));
        compare(&motion, &e["MoveFrames"], owner);
        let before = snapshot(&mut sql);
        assert_eq!(before, before_walk, "C35 pure runtime");
        let fault = e["Fault"] == true;
        if fault {
            trigger(&mut sql, id, false);
        }
        c.stream.shutdown(std::net::Shutdown::Write).unwrap();
        let err = c
            .try_frame()
            .expect_err("actual native server closed after disconnect cleanup");
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
        drop(c);
        if fault {
            sql.query_drop("DROP TRIGGER fixed_resume_fault").unwrap();
        }
        let after = snapshot(&mut sql);
        assert_eq!(
            character(&after, id).state().unwrap(),
            character(&e["After"], id).state().unwrap()
        );
        let label = format!("{owner}-return");
        let mut q = connect(auth_addr, game_addr, session(&source, &label));
        select(&mut q, 0);
        let restore_before = snapshot(&mut sql);
        let restore = scope(&q.exchange(36, &decode(&source["Cases"][0]["Body"])));
        compare(&restore, &e["RestoreFrames"], owner);
        let restore_after = snapshot(&mut sql);
        offline_cases.push(json!({"Account":owner,"Role":id,"Saved":e["Saved"],"Fault":fault,"Body":e["Body"],"Scene":enc(&frames),"MoveFrames":enc(&motion),"BeforeWalk":before_walk,"Before":before,"After":after,"RestoreBefore":restore_before,"RestoreAfter":restore_after,"RestoreFrames":enc(&restore)}));
        q.exchange(7, &[]);
    }
    let mut entry_cases = Vec::new();
    let mut active: Option<Client> = None;
    let mut last_owner = "";
    for e in source["EntryCases"].as_array().unwrap() {
        let owner = e["Account"].as_str().unwrap();
        let id = e["Role"].as_u64().unwrap() as u16;
        if last_owner != owner {
            if let Some(mut c) = active.take() {
                c.exchange(7, &[]);
            }
            let mut c = connect(auth_addr, game_addr, session(&source, owner));
            select(&mut c, 0);
            let scene = scope(&c.exchange(36, &decode(&e["AreaBody"])));
            compare(&scene, &e["Scene"], owner);
            let motion = c.exchange(35, &decode(&e["WalkBody"]));
            compare(&motion, &e["Motion"], owner);
            active = Some(c);
            last_owner = owner;
        }
        let c = active.as_mut().unwrap();
        if e["Return"] == true {
            c.exchange(7, &[]);
            select(c, 0);
            let before = snapshot(&mut sql);
            let frames = scope(&c.exchange(36, &decode(&e["Body"])));
            compare(&frames, &e["Frames"], "entry return");
            let after = snapshot(&mut sql);
            entry_cases.push(json!({"Account":owner,"Role":id,"Return":true,"Body":e["Body"],"Before":before,"After":after,"Frames":enc(&frames)}));
            continue;
        }
        let before = snapshot(&mut sql);
        let fault = e["Fault"] == true;
        if fault {
            sql.query_drop("CREATE TRIGGER entry_fatigue_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue')<=>JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual entry fatigue failure'; END IF; END").unwrap();
        }
        let frames = c.exchange(16, &decode(&e["Body"]));
        if fault {
            sql.query_drop("DROP TRIGGER entry_fatigue_fault").unwrap();
        }
        compare(&frames, &e["Frames"], owner);
        let after = snapshot(&mut sql);
        assert_eq!(
            character(&after, id).state().unwrap(),
            character(&e["After"], id).state().unwrap()
        );
        entry_cases.push(json!({"Account":owner,"Role":id,"Index":e["Index"],"Fault":fault,"Body":e["Body"],"Before":before,"After":after,"Frames":enc(&frames)}));
    }
    if let Some(mut c) = active.take() {
        c.exchange(7, &[]);
    }
    assert_eq!(offline_cases.len(), 3);
    assert_eq!(entry_cases.len(), 5);
    let mut watcher = connect(auth_addr, game_addr, session(&source, "doorwatch"));
    select(&mut watcher, 0);
    watcher.exchange(36, &decode(&source["Cases"][0]["Body"]));
    let mut door_cases = Vec::new();
    let mut door_mutation = None;
    for e in source["DoorCases"].as_array().unwrap() {
        let owner = e["Account"].as_str().unwrap();
        let id = e["Role"].as_u64().unwrap() as u16;
        let mut c = connect(auth_addr, game_addr, session(&source, owner));
        select(&mut c, 0);
        if owner == "dooraba" {
            door_mutation = Some(external_mutation(&mut c, &mut sql, &source, owner));
        }
        watcher.probe();
        let before = snapshot(&mut sql);
        let body = decode(&e["Body"]);
        let delay = e["Delay"] == true;
        let fault = e["Fault"] == true;
        let held = e["Held"] == true;
        if delay || fault {
            trigger(&mut sql, id, delay);
        }
        let start = if held {
            let f = c.exchange(623, &body);
            assert!(
                scope(&f).is_empty(),
                "actual C623 waits for motion; no final C35"
            );
            f
        } else {
            c.send(35, &body);
            Vec::new()
        };
        compare(&start, &e["Start"], owner);
        let frames = vec![c.frame(), c.frame()];
        compare(&frames, &e["Frames"], owner);
        let mut blocked = false;
        let mut during = Value::Null;
        if delay {
            for _ in 0..150 {
                let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
                if count.unwrap_or(0) > 0 {
                    blocked = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(
                blocked,
                "actual source parity SQL is blocked after both scene frames"
            );
            during = snapshot(&mut sql);
            assert_eq!(during, before);
        }
        let post = c.probe();
        if delay || fault {
            sql.query_drop("DROP TRIGGER fixed_resume_fault").unwrap();
        }
        let after = snapshot(&mut sql);
        assert_eq!(
            character(&after, id).state().unwrap(),
            character(&e["After"], id).state().unwrap()
        );
        let observer = watcher.probe();
        compare(&post, &e["Post"], owner);
        compare(&observer, &e["Observer"], owner);
        let mut late = Value::Null;
        if owner == "held" {
            let le = &e["Late"];
            let old = snapshot(&mut sql);
            let first = c.exchange(35, &decode(&le["Body35"]));
            let second = c.exchange(36, &decode(&le["Body36"]));
            let peer = watcher.probe();
            compare(&first, &le["Frames35"], "late C35");
            compare(&second, &le["Frames36"], "late C36");
            compare(&peer, &le["Peer"], "late peer");
            let unchanged = snapshot(&mut sql);
            assert_eq!(old, unchanged);
            let valid = c.exchange(35, &decode(&le["Valid"]));
            let valid_peer: Vec<_> = watcher
                .probe()
                .into_iter()
                .filter(|f| op(f) == 22)
                .collect();
            compare(&valid, &le["ValidOrigin"], "valid C35");
            compare(&valid_peer, &le["ValidPeer"], "valid peer");
            late = json!({"Before":old,"After":unchanged,"Body35":le["Body35"],"Body36":le["Body36"],"Frames35":enc(&first),"Frames36":enc(&second),"Peer":enc(&peer),"Valid":le["Valid"],"ValidOrigin":enc(&valid),"ValidPeer":enc(&valid_peer)});
        }
        let leave_before = snapshot(&mut sql);
        c.exchange(7, &[]);
        let leave_after = snapshot(&mut sql);
        watcher.probe();
        select(&mut c, 0);
        watcher.probe();
        let retry_before = snapshot(&mut sql);
        let retry = scope(&c.exchange(35, &decode(&source["DoorCases"][0]["Body"])));
        let retry_after = snapshot(&mut sql);
        watcher.probe();
        compare(&retry, &e["RetryFrames"], owner);
        door_cases.push(json!({"Account":owner,"Role":id,"Opcode":e["Opcode"],"Body":e["Body"],"Start":enc(&start),"Frames":enc(&frames),"Post":enc(&post),"Observer":enc(&observer),"Held":held,"Delay":delay,"Fault":fault,"Saved":e["Saved"],"Blocked":blocked,"Before":before,"During":during,"After":after,"Late":late,"LeaveBefore":leave_before,"LeaveAfter":leave_after,"LeaveSaved":e["LeaveSaved"],"RetryBefore":retry_before,"RetryAfter":retry_after,"RetryFrames":enc(&retry),"RetrySaved":e["RetrySaved"]}));
        c.exchange(7, &[]);
        watcher.probe();
    }
    watcher.exchange(7, &[]);
    assert_eq!(door_cases.len(), 5);
    drop(back);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 18);
    assert_eq!(mutations.len(), 13);
    assert_eq!(cargo_cases.len(), 5);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Mutations":mutations,"CargoCases":cargo_cases,"Reset":reset,"OfflineCases":offline_cases,"OfflineMutation":offline_mutation,"EntryCases":entry_cases,"DoorCases":door_cases,"DoorMutation":door_mutation});
    std::fs::write(
        std::env::var("RUST_TOWN_RESUME_FIXED_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_RESUME_FIXED_PASS cases=18 mutations=13 cargo=5 reset=1");
    println!("NATIVE_TOWN_RESUME_EXIT_PASS offline=3 entry=3 return=2");
    println!("NATIVE_TOWN_RESUME_DOOR_PASS cases=5 delayed=2 held=2 late=1");
}

fn external_mutation(c: &mut Client, sql: &mut Conn, source: &Value, owner: &str) -> Value {
    let e = if owner == "dooraba" {
        &source["DoorMutation"]
    } else if owner == "offaba" {
        &source["OfflineMutation"]
    } else {
        source["Mutations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["Account"] == owner && e.get("Aba").is_some())
            .unwrap()
    };
    let before = snapshot(sql);
    assert_eq!(pool(&before, owner), pool(&e["Before"], owner));
    external_fixed_write(sql, owner, 1);
    let aba = e["Aba"].as_bool().unwrap();
    if aba {
        external_fixed_write(sql, owner, -1);
    }
    let after = snapshot(sql);
    assert_eq!(pool(&after, owner), pool(&e["After"], owner));
    assert_eq!(before["Characters"], after["Characters"]);
    let roster: Vec<_> = c
        .exchange(8, &[])
        .into_iter()
        .filter(|f| op(f) == 2)
        .collect();
    assert!(!roster.is_empty());
    json!({"Account":owner,"Aba":aba,"Before":before,"After":after,"RosterFrames":enc(&roster)})
}
