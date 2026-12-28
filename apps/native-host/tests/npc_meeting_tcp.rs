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
fn compare_list(frames: &[Vec<u8>], want: &Value, name: &str) {
    let wanted = want.as_array().unwrap();
    assert_eq!(
        frames.len(),
        wanted.len(),
        "{name} actual {:?} expected {:?}",
        frames.iter().map(|f| op(f)).collect::<Vec<_>>(),
        wanted.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    for (f, w) in frames.iter().zip(wanted) {
        compare_frame(f, w);
    }
}
fn encode(frames: &[Vec<u8>]) -> Vec<String> {
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}
fn scoped(opcode: u16, frames: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    frames
        .into_iter()
        .filter(|frame| match opcode {
            4 => matches!(op(frame), 4 | 561),
            36 => matches!(op(frame), 23 | 24),
            7 => op(frame) == 7,
            _ => true,
        })
        .collect()
}
fn role_state(p: &Value, id: u16) -> Value {
    p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| serde_json::from_str::<CharacterRecord>(raw.as_str().unwrap()).unwrap())
        .find(|row| row.id == id)
        .unwrap()
        .state()
        .unwrap()
}
fn trigger(sql: &mut Conn, id: u16) {
    let field = |side: &str| {
        format!(
            "JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.npc_quest_ready')"
        )
    };
    sql.query_drop(format!("CREATE TRIGGER npc_meet_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({}<=>{}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual NPC meeting save failure'; END IF; END", field("NEW"), field("OLD"))).unwrap();
}

#[test]
#[ignore = "actual original NPC meeting via normal HTTP/TCP and isolated MySQL; Actions only"]
fn source_npc_meeting() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_NPC_MEETING_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_NPC_MEETING_TCP_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_npc_meeting_rust_")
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
    let config_path = std::path::PathBuf::from(std::env::var("RUST_NPC_MEETING_EVIDENCE").unwrap())
        .with_file_name("npc-meeting-settings.json");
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
    let sessions = source["Sessions"].as_array().unwrap();
    let scope = std::env::var("NPC_MEET_WAVE").unwrap_or_default();
    let (expected_cases, expected_sessions) = match scope.as_str() {
        "2" => (406, 76),
        "3" => (139, 26),
        _ => (720, 136),
    };
    assert_eq!(sessions.len(), expected_sessions);
    for session in sessions {
        let label = session["Label"].as_str().unwrap();
        let mut client = connect(auth_addr, game_addr, session);
        for e in source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["Label"] == label)
        {
            let name = e["Name"].as_str().unwrap();
            let opcode = e["Opcode"].as_u64().unwrap() as u16;
            assert!(matches!(opcode, 4 | 7 | 33 | 36));
            let id = e["Role"].as_u64().unwrap() as u16;
            let quest = e["Quest"].as_u64().unwrap() as u32;
            assert!(matches!(
                quest,
                3159 | 3181
                    | 3221
                    | 3222
                    | 3330
                    | 3161
                    | 3165
                    | 3167
                    | 3176
                    | 3166
                    | 3184
                    | 3186
                    | 3289
                    | 3329
                    | 3172
                    | 3180
                    | 3195
                    | 3174
                    | 3175
                    | 3219
                    | 3220
                    | 3253
                    | 3288
                    | 3192
                    | 3217
                    | 3225
                    | 3252
                    | 3279
                    | 3280
                    | 3194
                    | 3196
                    | 3207
                    | 3208
                    | 3216
                    | 3226
                    | 3234
                    | 3235
                    | 3251
                    | 3254
                    | 3227
                    | 3231
                    | 3250
                    | 3268
                    | 3255
                    | 3267
                    | 3277
                    | 3266
                    | 3276
                    | 3282
                    | 3290
                    | 3294
                    | 3298
                    | 3324
                    | 3328
                    | 3331
                    | 3173
                    | 3193
                    | 3269
                    | 3345
            ));
            let key = quest.to_string();
            let before = snapshot(&mut sql);
            if e["Fault"] == true {
                assert_eq!(opcode, 33);
                trigger(&mut sql, id);
            }
            let frames = scoped(opcode, client.exchange(opcode, &decode(&e["Body"])));
            if e["Fault"] == true {
                sql.query_drop("DROP TRIGGER npc_meet_fault").unwrap();
            }
            let after = snapshot(&mut sql);
            if opcode == 33 {
                compare_list(&frames, &e["Frames"], name);
                let actual_delta =
                    after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap();
                let source_delta = e["After"]["Revision"].as_i64().unwrap()
                    - e["Before"]["Revision"].as_i64().unwrap();
                assert_eq!(actual_delta, source_delta, "{label} {name} revision");
                let rejected = matches!(name, "before-exit" | "wrong-flag" | "save-fault");
                if rejected || name == "repeat" {
                    assert_eq!(before, after, "{label} {name} read only");
                } else {
                    let mut expected = role_state(&before, id);
                    if expected.get("npc_quest_ready").is_none_or(Value::is_null) {
                        expected["npc_quest_ready"] = json!({});
                    }
                    expected["npc_quest_ready"][key.as_str()] = json!(true);
                    assert_eq!(role_state(&after, id), expected);
                    for field in ["Globals", "Accounts", "Documents"] {
                        assert_eq!(before[field], after[field]);
                    }
                }
            } else if opcode == 4 {
                // Select/reselect must be genuine; match the quest view only
                // at reconnect rather than asserting unrelated login state.
                assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
                if name == "reselect" {
                    let actual = frames.iter().rfind(|f| f[0] == 0 && op(f) == 561).unwrap();
                    let expected = e["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .rfind(|f| {
                            let f = decode(f);
                            f[0] == 0 && op(&f) == 561
                        })
                        .unwrap();
                    compare_frame(actual, expected);
                    assert_eq!(
                        role_state(&before, id)["npc_quest_ready"][key.as_str()],
                        true
                    );
                    assert_eq!(
                        role_state(&after, id)["npc_quest_ready"][key.as_str()],
                        true
                    );
                }
            } else if opcode == 36 {
                assert!(frames.iter().any(|f| op(f) == 23));
                assert!(frames.iter().any(|f| op(f) == 24));
            }
            cases.push(json!({
                "Account":e["Account"],"Label":label,"Name":name,"Quest":quest,"Role":id,
                "Opcode":opcode,"Body":e["Body"],"Fault":e["Fault"],
                "Before":before,"After":after,"Frames":encode(&frames)
            }));
        }
    }
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), expected_cases);
    let evidence = json!({
        "SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],
        "Complete":true,"Cases":cases
    });
    std::fs::write(
        std::env::var("RUST_NPC_MEETING_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!(
        "NATIVE_NPC_MEETING_TCP_PASS cases={} sessions={}",
        cases.len(),
        sessions.len()
    );
}
