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

fn area(area: u8) -> Vec<u8> {
    let mut b = vec![0; 20];
    b[..4].copy_from_slice(&38u32.to_le_bytes());
    b[4] = area;
    b[5..7].copy_from_slice(&622u16.to_le_bytes());
    b[7..9].copy_from_slice(&196u16.to_le_bytes());
    b[9] = 5;
    b
}
fn town(c: &mut Client, slot: u16) {
    select(c, slot);
    c.exchange(1715, &[]);
    c.exchange(36, &area(0));
}
fn trigger(sql: &mut Conn, id: u16, delay: bool) {
    let f = |side: &str| {
        format!(
            "JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.npc_favor_cn')"
        )
    };
    sql.query_drop(format!("CREATE TRIGGER favor_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({}<=>{}) THEN {} END IF; END",f("NEW"),f("OLD"),if delay{"DO SLEEP(2);"}else{"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual favor gift save failure';"})).unwrap();
}
fn case(c: &mut Client, sql: &mut Conn, e: &Value) -> Value {
    let name = e["Name"].as_str().unwrap();
    eprintln!("appearance {name}");
    let before = snapshot(sql);
    let role = e["Role"].as_u64().unwrap() as u16;
    if e["Fault"] == true {
        trigger(sql, role, false);
    }
    let frames = c.exchange(806, &decode(&e["Body"]));
    if e["Fault"] == true {
        sql.query_drop("DROP TRIGGER favor_fault").unwrap();
    }
    let after = snapshot(sql);
    let expected = e["Frames"].as_array().unwrap();
    assert_eq!(
        frames.len(),
        expected.len(),
        "{name} frames {:?} vs {:?}",
        frames.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expected.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    for (f, w) in frames.iter().zip(expected) {
        compare_frame(f, w);
    }
    json!({"Name":name,"Role":role,"Body":e["Body"],"Success":e["Success"],"Fault":e["Fault"],"Before":before,"After":after,"Frames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()})
}
#[test]
#[ignore = "actual C806 gift source TCP/MySQL; Actions only"]
fn source_npc_favor_gift() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_NPC_FAVOR_GIFT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_NPC_FAVOR_GIFT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_npc_favor_gift_rust_")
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
        std::path::PathBuf::from(std::env::var("RUST_NPC_FAVOR_GIFT_EVIDENCE").unwrap())
            .with_file_name("favor-settings.json");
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
        Some(config_path),
    )
    .unwrap();
    let mut c = connect(auth_address, address, session(&source, "main"));
    let mut cases = Vec::new();
    let mut peer = None;
    for e in source["Cases"].as_array().unwrap().iter().take(19) {
        match e["Name"].as_str().unwrap() {
            "bad-list" => town(&mut c, 0),
            "new-relation" => {
                c.exchange(36, &area(1));
            }
            "dungeon-select" => {
                c.exchange(36, &area(2));
                assert!(
                    c.exchange(16, &[3, 0, 0, 0, 0])
                        .iter()
                        .any(|f| f[0] == 1 && op(f) == 16 && f[16] == 1)
                );
            }
            "under-level" => {
                c.exchange(7, &[]);
                town(&mut c, 1);
            }
            "foreign-isolated" => {
                c.exchange(7, &[]);
                town(&mut c, 0);
                let mut other = connect(auth_address, address, session(&source, "foreign"));
                town(&mut other, 0);
                c.probe();
                other.probe();
                c.exchange(36, &area(1));
                other.probe();
                peer = Some(other);
            }
            _ => {}
        }
        cases.push(case(&mut c, &mut sql, e));
    }
    let mut peer = peer.unwrap();
    let peer_frames = peer.probe();
    assert!(
        !peer_frames
            .iter()
            .any(|f| matches!(op(f), 733 | 806 | 488 | 14 | 561))
    );
    let mut barrier = connect(auth_address, address, session(&source, "barrier"));
    barrier.probe();
    let expected = &source["Reset"];
    let id = expected["Role"].as_u64().unwrap() as u16;
    let before = snapshot(&mut sql);
    trigger(&mut sql, id, true);
    c.send(806, &decode(&expected["Body"]));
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
    sql.query_drop("DROP TRIGGER favor_fault").unwrap();
    let after = snapshot(&mut sql);
    let mut back = connect(auth_address, address, session(&source, "reconnect"));
    let reselect = select(&mut back, 0);
    compare_frame(&reselect, &expected["Reselect"]);
    let reconnect = snapshot(&mut sql);
    let reset = json!({"Role":id,"Body":expected["Body"],"Before":before,"After":after,"Reconnect":reconnect,"Blocked":blocked,"Reselect":STANDARD.encode(reselect),"Peer":peer_frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>()});
    drop(back);
    drop(peer);
    drop(barrier);
    let mut q = connect(auth_address, address, session(&source, "quest"));
    town(&mut q, 0);
    let accepted = accept(
        &mut q,
        &source["Active"]["Frames"],
        &decode(&source["Active"]["Accept"]),
    );
    let active = json!({"Account":"quest","Role":source["Active"]["Role"],"Accept":source["Active"]["Accept"],"Frames":accepted});
    cases.push(case(
        &mut q,
        &mut sql,
        source["Cases"].as_array().unwrap().last().unwrap(),
    ));
    q.exchange(7, &[]);
    drop(q);
    let mut boundaries = Vec::new();
    for e in source["Boundaries"].as_array().unwrap() {
        let owner = e["Account"].as_str().unwrap();
        let role = e["Role"].as_u64().unwrap() as u16;
        let index = e["Index"].as_u64().unwrap() as usize;
        let success = e["Success"].as_bool().unwrap();
        let mut q = connect(auth_address, address, session(&source, owner));
        town(&mut q, 0);
        let accepted = accept(&mut q, &e["Accept"], &decode(&source["Active"]["Accept"]));
        let before = snapshot(&mut sql);
        let row = store
            .characters(owner)
            .unwrap()
            .into_iter()
            .find(|r| r.id == role)
            .unwrap();
        assert_eq!(row.state().unwrap()["accepted_quests"], json!([3145]));
        let result = dof100_native_host::npc_favor::gift(
            &store,
            Some(&row),
            true,
            "Town",
            (38, 0),
            &decode(&e["Body"]),
            (now / 1000) as i64,
        )
        .unwrap()
        .expect("supported gift boundary");
        assert_eq!(result.saved.is_some(), success);
        let selected = result.saved.as_ref().map_or(&row, |v| &v.character);
        assert_eq!(selected.state().unwrap()["accepted_quests"], json!([3145]));
        let mut frames = Vec::new();
        let mut failed = Vec::new();
        let send_result = dof100_native_host::npc_favor::publish(&result.packets, |p| {
            let frame = dof100_wire::encode_native_server_packet(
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
                failed = frame;
                return Err(io::Error::other("Exact C806 sender failure"));
            }
            frames.push(frame);
            Ok(())
        });
        assert!(send_result.is_err());
        assert_eq!(frames.len(), index);
        compare_frame(&failed, &e["FailedFrame"]);
        for (f, w) in frames.iter().zip(e["Frames"].as_array().unwrap()) {
            compare_frame(f, w);
        }
        let after = snapshot(&mut sql);
        // The live TCP actor established owner/phase/accepted quest. Only
        // the direct sender was faulted here; actual socket RST is covered
        // separately by the retained first-ACK test.
        drop(q);
        std::thread::sleep(Duration::from_secs(1));
        let mut again = connect(
            auth_address,
            address,
            session(&source, &format!("reconnect-{owner}")),
        );
        let re = again.exchange(4, &[0, 0]);
        assert!(re.iter().any(|f| op(f) == 4 && f[0] == 1 && f[16] == 1));
        let favor = re.iter().find(|f| op(f) == 733).unwrap();
        let quest = re.iter().rev().find(|f| op(f) == 561).unwrap();
        compare_frame(favor, &e["Favor"]);
        compare_frame(quest, &e["Quest"]);
        let reconnect = snapshot(&mut sql);
        boundaries.push(json!({"Account":owner,"Role":role,"Index":index,"Success":success,"Body":e["Body"],"Before":before,"After":after,"Accept":accepted,
            "Frames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"FailedFrame":STANDARD.encode(failed),"Selected":selected,"Reconnect":reconnect,"Favor":STANDARD.encode(favor),"Quest":STANDARD.encode(quest)}));
        again.exchange(7, &[]);
    }
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 20);
    assert_eq!(boundaries.len(), 8);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Reset":reset,"Active":active,"Boundaries":boundaries});
    std::fs::write(
        std::env::var("RUST_NPC_FAVOR_GIFT_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_NPC_FAVOR_GIFT_PASS cases=20 reset=1 boundaries=8");
}

fn accept(c: &mut Client, w: &Value, request: &[u8]) -> Vec<String> {
    let all = c.exchange(31, request);
    let frames: Vec<_> = all.iter().filter(|f| matches!(op(f), 31 | 561)).collect();
    assert!(
        frames
            .iter()
            .any(|f| op(f) == 31 && f[0] == 1 && f[16] == 1)
    );
    assert!(frames.iter().any(|f| op(f) == 561));
    let expected = w.as_array().unwrap();
    assert_eq!(frames.len(), expected.len());
    for (f, w) in frames.iter().zip(expected) {
        compare_frame(f, w);
    }
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}
