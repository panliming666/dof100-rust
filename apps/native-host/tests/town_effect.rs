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

struct Clock {
    wall: AtomicU64,
    tick: AtomicU64,
}
impl HostClock for Clock {
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst) as i64)
    }
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.wall.load(Ordering::SeqCst))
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

fn area(area: u8, x: u16, y: u16) -> Vec<u8> {
    let mut b = vec![0; 20];
    b[..4].copy_from_slice(&38u32.to_le_bytes());
    b[4] = area;
    b[5..7].copy_from_slice(&x.to_le_bytes());
    b[7..9].copy_from_slice(&y.to_le_bytes());
    b[9] = 5;
    b
}
fn trigger(sql: &mut Conn, id: u16, delay: bool) {
    let f = |side: &str| {
        format!(
            "JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.inventory')"
        )
    };
    sql.query_drop(format!("CREATE TRIGGER effect_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({}<=>{}) THEN {} END IF; END",f("NEW"),f("OLD"),if delay{"DO SLEEP(2);"}else{"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual effect save failure';"})).unwrap();
}
fn compare(frames: &[Vec<u8>], e: &Value, name: &str) {
    let wants = e.as_array().unwrap();
    assert_eq!(
        frames.len(),
        wants.len(),
        "{name} frames {:?} versus {:?}",
        frames.iter().map(|f| op(f)).collect::<Vec<_>>(),
        wants.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    for (f, w) in frames.iter().zip(wants) {
        compare_frame(f, w);
    }
}
fn enc(frames: &[Vec<u8>]) -> Vec<String> {
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}
fn peer_frames(viewers: &mut std::collections::BTreeMap<String, Client>, e: &Value) -> Value {
    let mut peers = serde_json::Map::new();
    for (name, p) in viewers {
        let f: Vec<_> = p.probe().into_iter().filter(|f| op(f) == 219).collect();
        compare(&f, &e[name], name);
        peers.insert(name.clone(), json!(enc(&f)));
    }
    Value::Object(peers)
}
#[test]
#[ignore = "actual C251 pure town effects source TCP and MySQL; Actions only"]
fn source_town_effect() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_EFFECT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_TOWN_EFFECT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_effect_rust_")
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
    let clock = Arc::new(Clock {
        wall: AtomicU64::new(now),
        tick: AtomicU64::new(100_000),
    });
    let config_path = std::path::PathBuf::from(std::env::var("RUST_TOWN_EFFECT_EVIDENCE").unwrap())
        .with_file_name("town-effect-settings.json");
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
        clock.clone(),
        Some(config_path),
    )
    .unwrap();
    let mut c = connect(auth_addr, game_addr, session(&source, "actor"));
    let mut viewers = std::collections::BTreeMap::new();
    let mut cases = Vec::new();
    let id = store.characters("actor").unwrap()[0].id;
    for e in source["Cases"].as_array().unwrap() {
        let name = e["Name"].as_str().unwrap();
        eprintln!("town effect {name}");
        match name {
            "bad-shape" => {
                select(&mut c, 0);
                for v in ["visible", "far", "private"] {
                    let mut p = connect(auth_addr, game_addr, session(&source, v));
                    select(&mut p, 0);
                    if v == "far" {
                        p.exchange(36, &area(2, 300, 250));
                    }
                    if v == "visible" {
                        p.exchange(36, &area(0, 622, 196));
                    }
                    viewers.insert(v.to_owned(), p);
                    c.probe();
                }
                for p in viewers.values_mut() {
                    p.probe();
                }
            }
            "pure-2680401" => {
                c.exchange(36, &area(0, 622, 196));
                for p in viewers.values_mut() {
                    p.probe();
                }
                c.probe();
            }
            "dungeon-select" => {
                c.exchange(36, &area(2, 300, 250));
                for p in viewers.values_mut() {
                    p.probe();
                }
                assert!(
                    c.exchange(16, &[3, 0, 0, 0, 0])
                        .iter()
                        .any(|f| f[0] == 1 && op(f) == 16 && f[16] == 1)
                );
            }
            "fresh-long" | "reselect-cooldown-cleared" => {
                c.exchange(7, &[]);
                select(&mut c, 0);
                for p in viewers.values_mut() {
                    p.probe();
                }
            }
            _ => {}
        }
        if e["Age"] == true {
            clock.tick.fetch_add(10_001, Ordering::SeqCst);
        }
        let before = snapshot(&mut sql);
        if e["Fault"] == true {
            trigger(&mut sql, id, false);
        }
        let frames = c.exchange(251, &decode(&e["Body"]));
        if e["Fault"] == true {
            sql.query_drop("DROP TRIGGER effect_fault").unwrap();
        }
        let after = snapshot(&mut sql);
        compare(&frames, &e["Frames"], name);
        let peers = peer_frames(&mut viewers, &e["Peer"]);
        cases.push(json!({"Name":name,"Body":e["Body"],"Success":e["Success"],"Selected":e["Selected"],"Age":e["Age"],"Fault":e["Fault"],"Visible":e["Visible"],"Before":before,"After":after,"Frames":enc(&frames),"Peer":peers}));
    }
    c.exchange(36, &area(0, 622, 196));
    for p in viewers.values_mut() {
        p.probe();
    }
    c.probe();
    clock.tick.fetch_add(10_001, Ordering::SeqCst);
    let e = &source["Reset"];
    let before = snapshot(&mut sql);
    trigger(&mut sql, id, true);
    c.send(251, &decode(&e["Body"]));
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
    let socket = socket2::Socket::from(c.stream);
    socket.set_linger(Some(Duration::ZERO)).unwrap();
    drop(socket);
    std::thread::sleep(Duration::from_secs(3));
    sql.query_drop("DROP TRIGGER effect_fault").unwrap();
    let after = snapshot(&mut sql);
    let peers = peer_frames(&mut viewers, &e["Peer"]);
    let mut back = connect(auth_addr, game_addr, session(&source, "reconnect"));
    select(&mut back, 0);
    let reconnect = snapshot(&mut sql);
    let reset = json!({"Role":id,"Body":e["Body"],"Before":before,"After":after,"Reconnect":reconnect,"Blocked":blocked,"Peer":peers});
    back.exchange(7, &[]);
    let mut boundaries = Vec::new();
    for e in source["Boundaries"].as_array().unwrap() {
        let owner = e["Account"].as_str().unwrap();
        let index = e["Index"].as_u64().unwrap() as usize;
        let mut q = connect(auth_addr, game_addr, session(&source, owner));
        select(&mut q, 0);
        let row = store.characters(owner).unwrap().remove(0);
        let before = snapshot(&mut sql);
        let tick = clock.monotonic_millis().unwrap();
        let timers = std::collections::BTreeMap::new();
        let ctx = dof100_native_host::town_effect::Context {
            owner: true,
            phase: "Town",
            dead: false,
            now: (now / 1000) as i64,
            tick,
            timers: &timers,
        };
        let result =
            dof100_native_host::town_effect::execute(&store, Some(&row), &decode(&e["Body"]), &ctx)
                .unwrap()
                .expect("source pure effect");
        assert!(result.saved.is_some());
        assert_eq!(result.cooldown, Some((10002625, tick + 100)));
        let mut frames = Vec::new();
        let mut failed = Vec::new();
        let mut peers_called = 0;
        let send_result = dof100_native_host::town_effect::publish(
            &result.packets,
            |p| {
                let f = dof100_wire::encode_native_server_packet(
                    dof100_wire::MessageKey {
                        class: p.class,
                        opcode: p.opcode,
                    },
                    0,
                    &p.body,
                    p.compressed,
                )
                .unwrap();
                if frames.len() == index {
                    failed = f;
                    return Err(io::Error::other("Exact C251 sender failure"));
                }
                frames.push(f);
                Ok(())
            },
            |_| {
                peers_called += 1;
                Ok(())
            },
        );
        assert!(send_result.is_err());
        assert_eq!(peers_called, usize::from(index == 2));
        assert_eq!(frames.len(), index);
        compare(&frames, &e["Frames"], owner);
        compare_frame(&failed, &e["FailedFrame"]);
        let after = snapshot(&mut sql);
        boundaries.push(json!({"Account":owner,"Role":row.id,"Index":index,"Body":e["Body"],"Before":before,"After":after,"Frames":enc(&frames),"FailedFrame":STANDARD.encode(failed),"Ready":tick+100,"Tick":tick,"End":tick,"PeersCalled":peers_called}));
        drop(q);
    }
    select(&mut back, 0);
    back.exchange(36, &area(0, 622, 196));
    for p in viewers.values_mut() {
        p.probe();
    }
    let mut healthy = connect(auth_addr, game_addr, session(&source, "healthy"));
    select(&mut healthy, 0);
    healthy.exchange(36, &area(0, 622, 196));
    viewers.insert("healthy".to_owned(), healthy);
    for p in viewers.values_mut() {
        p.probe();
    }
    back.probe();
    assert_eq!(game.peer_delivery_failures(), 0);
    let mut peer_cases = Vec::new();
    for e in source["PeerCases"].as_array().unwrap() {
        let name = e["Name"].as_str().unwrap();
        if name == "new-peer-receives" {
            let mut returned = connect(auth_addr, game_addr, session(&source, "visible-return"));
            select(&mut returned, 0);
            returned.exchange(36, &area(0, 622, 196));
            viewers.insert("visible".to_owned(), returned);
            for p in viewers.values_mut() {
                p.probe();
            }
            back.probe();
        }
        clock.tick.fetch_add(10_001, Ordering::SeqCst);
        let before = snapshot(&mut sql);
        let failure = e["Failed"] == true;
        let mut blocked = false;
        let all_frames = if failure {
            trigger(&mut sql, id, true);
            back.send(251, &decode(&e["Body"]));
            back.send(637, &[]);
            for _ in 0..150 {
                let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
                if count.unwrap_or(0) > 0 {
                    blocked = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(blocked);
            let mut target = viewers.remove("visible").unwrap();
            target.send(637, &[]);
            std::thread::sleep(Duration::from_millis(100));
            let socket = socket2::Socket::from(target.stream);
            socket.set_linger(Some(Duration::ZERO)).unwrap();
            drop(socket);
            let frames = back.until_barrier();
            sql.query_drop("DROP TRIGGER effect_fault").unwrap();
            assert_eq!(
                game.peer_delivery_failures(),
                1,
                "actual N219 failed target was retired, not the origin"
            );
            std::thread::sleep(Duration::from_millis(300));
            frames
        } else {
            back.exchange(251, &decode(&e["Body"]))
        };
        let frames: Vec<_> = all_frames
            .iter()
            .filter(|f| matches!(op(f), 251 | 219 | 14))
            .cloned()
            .collect();
        compare(&frames, &e["Frames"], name);
        let peers = peer_frames(&mut viewers, &e["Peer"]);
        back.probe();
        assert_eq!(
            game.peer_delivery_failures(),
            u32::from(name != "before-peer-failure")
        );
        let after = snapshot(&mut sql);
        peer_cases.push(json!({"Name":name,"Role":id,"Target":e["Target"],"Body":e["Body"],"Before":before,"After":after,"Frames":enc(&frames),"AllFrames":enc(&all_frames),"Peer":peers,"Failed":failure,"Blocked":blocked,"TargetOnline":viewers.contains_key("visible"),"HealthyOnline":viewers.contains_key("healthy"),"FailedCount":game.peer_delivery_failures()}));
    }
    back.exchange(7, &[]);
    assert_eq!(peer_cases.len(), 3);
    drop(viewers);
    drop(back);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 20);
    assert_eq!(boundaries.len(), 3);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Boundaries":boundaries,"Reset":reset,"PeerCases":peer_cases});
    std::fs::write(
        std::env::var("RUST_TOWN_EFFECT_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_EFFECT_PASS cases=20 boundaries=3 reset=1");
    println!("NATIVE_TOWN_EFFECT_PEER_PASS cases=3 real-peer-N219-failure=1");
}
