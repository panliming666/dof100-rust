use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::Arc,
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

fn doc(s: &Value) -> Value {
    serde_json::from_str(
        s["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap()["Raw"]
            .as_str()
            .unwrap(),
    )
    .unwrap()
}
fn progress(s: &Value, slot: usize) -> i64 {
    doc(s)["Festivals"]["tcp_account"]["Journey"]["Progress"][slot]
        .as_i64()
        .unwrap()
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
fn fatigue(s: &Value, id: i64) -> i64 {
    state(s, id)["fatigue"].as_i64().unwrap()
}
fn quantity(s: &Value, id: i64, item: i64) -> i64 {
    let st = state(s, id);
    if item == 0 {
        return st["gold"].as_i64().unwrap_or(0);
    }
    st["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row[1] == item)
        .map(|row| row[2].as_i64().unwrap())
        .sum()
}
fn ack(frames: &[Vec<u8>], opcode: u16) {
    let f = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == opcode)
        .unwrap_or_else(|| panic!("missing ack {opcode}"));
    assert_eq!(f[16], 1)
}
fn scoped(frames: &[Vec<u8>], ops: &[u16]) -> Vec<String> {
    frames
        .iter()
        .filter(|f| ops.contains(&op(f)))
        .map(|f| STANDARD.encode(f))
        .collect()
}
fn fault(sql: &mut Conn, slot: usize) {
    sql.query_drop(format!("CREATE TRIGGER journey_fact_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Progress[{slot}]')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Progress[{slot}]') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native Journey fact failure'; END IF; END")).unwrap()
}
fn town(c: &mut Client, slot: u16) {
    ack(&c.exchange(4, &slot.to_le_bytes()), 4);
    c.exchange(1715, &[]);
    c.exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
    c.exchange(35, &[194, 1, 74, 1, 2, 0, 0]);
    c.exchange(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
}
fn enter(c: &mut Client, sql: &mut Conn, slot: u16, id: i64, fail: bool) -> Value {
    if fail {
        fault(sql, 5)
    }
    let before = snapshot(sql);
    let frames = c.exchange(16, &[3, 0, 0, 0, 0]);
    let after = snapshot(sql);
    if fail {
        sql.query_drop("DROP TRIGGER journey_fact_fault").unwrap()
    }
    ack(&frames, 16);
    assert_eq!(fatigue(&before, id) - fatigue(&after, id), 1);
    assert_eq!(progress(&after, 5) - progress(&before, 5), i64::from(!fail));
    let repeat = c.exchange(16, &[3, 0, 0, 0, 0]);
    let repeat_after = snapshot(sql);
    assert!(!repeat.iter().any(|f| op(f) == 16));
    assert_eq!(fatigue(&repeat_after, id), fatigue(&after, id));
    assert_eq!(progress(&repeat_after, 5), progress(&after, 5));
    ack(&c.exchange(37, &[]), 37);
    json!({"Slot":slot,"Role":id,"Fault":fail,"Before":before,"After":after,"RepeatAfter":repeat_after,
        "Frames":scoped(&frames,&[16,28,29,36,120])})
}
struct Drop<'a> {
    key: u32,
    item: i64,
    count: i64,
    frame: &'a [u8],
}
fn pickup(c: &mut Client, sql: &mut Conn, slot: u16, id: i64, d: Drop<'_>, fail: bool) -> Value {
    let ps = if d.item == 0 { 7 } else { 10 };
    if fail {
        fault(sql, ps)
    }
    let before = snapshot(sql);
    let frames = c.exchange(43, &d.key.to_le_bytes());
    let after = snapshot(sql);
    if fail {
        sql.query_drop("DROP TRIGGER journey_fact_fault").unwrap()
    }
    ack(&frames, 43);
    assert_eq!(
        quantity(&after, id, d.item) - quantity(&before, id, d.item),
        d.count
    );
    assert_eq!(
        progress(&after, ps) - progress(&before, ps),
        i64::from(!fail)
    );
    assert!(
        state(&after, id)["dungeon_reward_receipts"]
            .as_object()
            .unwrap()
            .iter()
            .any(|(k, v)| k.starts_with("pickup:")
                && k.ends_with(&format!(":{}", d.key))
                && v == true)
    );
    let repeat = c.exchange(43, &d.key.to_le_bytes());
    let retry = snapshot(sql);
    ack(&repeat, 43);
    assert_eq!(state(&after, id), state(&retry, id));
    assert_eq!(progress(&after, ps), progress(&retry, ps));
    let ops = &[43, 39, 14, 53, 1292, 1785];
    json!({"Slot":slot,"Role":id,"Kind":if d.item==0{"gold"}else{"equipment"},"Fault":fail,"Key":d.key,"Item":d.item,"Count":d.count,"SourceFrame":STANDARD.encode(d.frame),"Before":before,"After":after,"RetryAfter":retry,"Frames":scoped(&frames,ops),"RetryFrames":scoped(&repeat,ops)})
}
#[test]
#[ignore = "requires pinned original source and dedicated loopback MySQL"]
fn source_journey_fact() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_JOURNEY_FACT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_JOURNEY_FACT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_journey_fact_rust_")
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
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_JOURNEY_FACT_EVIDENCE").unwrap())
            .with_file_name("activities-source.json");
    std::fs::write(&config_path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(SystemHostClock);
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

    let ids: Vec<i64> = source["Initial"]["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            serde_json::from_str::<CharacterRecord>(x.as_str().unwrap())
                .unwrap()
                .id
                .into()
        })
        .collect();
    let mut c = connect(auth_address, address, &source["Sessions"][0]);
    let mut entries = Vec::new();
    let mut picks = Vec::new();
    let mut gold = 0;
    let mut equip = 0;
    let mut kills = 0;
    let maps = source["Maps"].as_array().unwrap();
    let catalog = dof100_native_host::journey::NativeJourneyCatalog::pinned().unwrap();
    for slot in 0..12u16 {
        if gold == 2 && equip == 2 {
            break;
        }
        let id = ids[usize::from(slot)];
        town(&mut c, slot);
        entries.push(enter(&mut c, &mut sql, slot, id, slot == 0));
        let mut map = maps[0]["Map"].as_u64().unwrap();
        let mut seen = HashSet::new();
        for room in maps {
            let m = room["Map"].as_u64().unwrap();
            if m != map {
                ack(&c.exchange(45, &decode(&room["Move"])), 45);
                c.exchange(37, &[]);
                map = m;
            }
            for actor in room["Actors"].as_array().unwrap() {
                let actor = actor.as_u64().unwrap() as u32;
                if !seen.insert((map, actor)) {
                    continue;
                }
                let frames = c.exchange(39, &actor.to_le_bytes());
                kills += 1;
                for f in frames.iter().filter(|f| f[0] == 0 && op(f) == 38) {
                    let count = u16::from_le_bytes(f[18..20].try_into().unwrap()) as usize;
                    assert!(f.len() >= 20 + count * 161);
                    for i in 0..count {
                        let at = 20 + i * 161;
                        let read = |p: usize| u32::from_le_bytes(f[p..p + 4].try_into().unwrap());
                        let d = Drop {
                            key: read(at),
                            item: i64::from(read(at + 6)),
                            count: i64::from(read(at + 10)),
                            frame: f,
                        };
                        if d.item == 0 && gold < 2 {
                            picks.push(pickup(&mut c, &mut sql, slot, id, d, gold == 0));
                            gold += 1
                        } else if d.item != 0 && catalog.equipment(d.item).0 >= 0 && equip < 2 {
                            picks.push(pickup(&mut c, &mut sql, slot, id, d, equip == 0));
                            equip += 1
                        }
                    }
                }
                if gold == 2 && equip == 2 {
                    break;
                }
            }
            if gold == 2 && equip == 2 {
                break;
            }
        }
        c.exchange(7, &[]);
    }
    assert_eq!(
        (gold, equip),
        (2, 2),
        "actual native ground search, kills={kills}"
    );
    let id = ids[12];
    town(&mut c, 12);
    entries.push(enter(&mut c, &mut sql, 12, id, false));
    c.exchange(7, &[]);
    town(&mut c, 12);
    let before = snapshot(&mut sql);
    let old = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue') AS CHAR)";
    let next = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue') AS CHAR)";
    sql.query_drop(format!("CREATE TRIGGER journey_entry_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND {next}<>{old} THEN DO SLEEP(2); END IF; END")).unwrap();
    c.send(16, &[3, 0, 0, 0, 0]);
    let mut blocked = false;
    for _ in 0..150 {
        let count:Option<u64>=sql.query_first("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()").unwrap();
        if count.unwrap_or(0) > 0 {
            blocked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(blocked, "real native entry persistence delay");
    let socket = socket2::Socket::from(c.stream);
    socket.set_linger(Some(Duration::ZERO)).unwrap();
    drop(socket);
    std::thread::sleep(Duration::from_secs(3));
    sql.query_drop("DROP TRIGGER journey_entry_delay").unwrap();
    let after = snapshot(&mut sql);
    assert_eq!(fatigue(&before, id) - fatigue(&after, id), 1);
    assert_eq!(progress(&before, 5), progress(&after, 5));
    let mut retry = connect(auth_address, address, &source["Sessions"][1]);
    town(&mut retry, 12);
    let reconnect = snapshot(&mut sql);
    assert_eq!(fatigue(&after, id), fatigue(&reconnect, id));
    assert_eq!(progress(&after, 5), progress(&reconnect, 5));
    retry.exchange(7, &[]);
    drop(retry);
    drop(game);
    drop(auth);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Entries":entries,"Pickups":picks,"Reset":{"Before":before,"After":after,"Reconnect":reconnect,"Role":id,"Blocked":blocked,"Kills":kills},"Complete":true});
    std::fs::write(
        std::env::var("RUST_JOURNEY_FACT_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!(
        "NATIVE_JOURNEY_FACT_PASS entries={} pickups=4 reset=1",
        entries.len()
    );
}
