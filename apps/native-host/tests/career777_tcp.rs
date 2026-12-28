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
    #[track_caller]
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

fn career_barrier(client: &mut Client, opcode: u16, body: &[u8], notices: usize) -> Vec<Vec<u8>> {
    client.send(opcode, body);
    client.send(469, &[]);
    let mut frames: Vec<Vec<u8>> = Vec::new();
    let mut seen = 0;
    for _ in 0..500 {
        let f = client.try_frame().unwrap_or_else(|error| {
            panic!(
                "career barrier opcode {opcode}, received {:?}: {error}",
                frames.iter().map(|f| op(f)).collect::<Vec<_>>()
            )
        });
        let hit = f[0] == 0 && op(&f) == 402;
        frames.push(f);
        if hit {
            seen += 1;
            if seen == notices {
                return frames;
            }
        }
    }
    panic!("ordinary career barrier missing");
}

fn career_connect(
    auth_address: SocketAddr,
    address: SocketAddr,
    owner: &str,
    login: &Value,
) -> Client {
    let reply = http_login(auth_address, &decode(&login["Body"]));
    assert_eq!(reply, decode(&login["Response"]));
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(c.frame()[..3], [1, 1, 0]);
    let body: Value = serde_json::from_slice(&decode(&login["Body"])).unwrap();
    let mut report = vec![0; 8];
    report.extend_from_slice(body["mac"].as_str().unwrap().as_bytes());
    c.send(585, &report);
    c.send(8, &[]);
    let mut seen = false;
    for _ in 0..30 {
        let f = c.frame();
        if f[..3] == [0, 2, 0] {
            seen = true;
        }
        if f[..3] == [0, 231, 6] {
            break;
        }
    }
    assert!(seen);
    let mut mid = (owner.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(owner.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 526]);
    c.send(1, &mid);
    let f = c.frame();
    assert_eq!(&f[..3], &[1, 1, 0]);
    assert_eq!(f[16], 1);
    c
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

fn verify_characters(actual: &Value, expected: &Value, label: &str) {
    let a = actual["Characters"].as_array().unwrap();
    let b = expected["Characters"].as_array().unwrap();
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        let row: CharacterRecord = serde_json::from_str(a.as_str().unwrap()).unwrap();
        let mut want: CharacterRecord = serde_json::from_str(b.as_str().unwrap()).unwrap();
        assert_eq!(row.state().unwrap(), want.state().unwrap(), "{label}");
        want.state_json = row.state_json.clone();
        assert_eq!(row, want, "{label}");
    }
}

#[test]
#[ignore = "actual C# and Rust ordinary warm career change; Actions only"]
fn source_career777() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CAREER777_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_CAREER777_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_career777_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    drop(store);
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    seed(&mut sql, &source);
    let entries = source["Entries"].as_array().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let owner = source["Owner"].as_str().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(0)));
    let mut evidence = Vec::new();
    for (label, start, end) in [
        ("invalid", 0, 4),
        ("change", 4, 8),
        ("high", 8, 9),
        ("awake", 9, 10),
        ("cap", 10, 11),
        ("fresh", 11, 12),
    ] {
        eprintln!("source career session {label}");
        let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
        let login = entries.iter().find(|e| e["Label"] == label).unwrap();
        let entered = entries
            .iter()
            .find(|e| e["Label"] == format!("{label}-entry"))
            .unwrap();
        clock
            .0
            .store(login["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_addr = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(store.clone(), pending.clone())),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        let mut client = career_connect(auth_addr, address, owner, login);
        clock
            .0
            .store(entered["Now"].as_u64().unwrap(), Ordering::SeqCst);
        let slot = entered["Slot"].as_u64().unwrap() as u16;
        let selection = career_barrier(&mut client, 4, &slot.to_le_bytes(), 2);
        assert!(selection.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        assert!(selection.iter().any(|f| f[..3] == [0, 227, 6]));
        let count = selection
            .iter()
            .find(|f| f[0] == 0 && op(f) == 1141)
            .unwrap();
        compare_frame(count, &entered["Price"]);
        career_barrier(&mut client, 1715, &[0; 16], 1);
        let mut closed = false;
        for case in &cases[start..end] {
            let name = case["Label"].as_str().unwrap();
            eprintln!("source career request {name}");
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            assert_eq!(opcode, 777);
            clock
                .0
                .store(case["Now"].as_u64().unwrap(), Ordering::SeqCst);
            let before = snapshot(&mut sql);
            let old_world: Value =
                serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
            let source_world: Value =
                serde_json::from_str(case["Before"]["Globals"].as_str().unwrap()).unwrap();
            assert_eq!(old_world, source_world, "original career world {name}");
            let actual = if case["Fault"] == true {
                sql.query_drop("CREATE TRIGGER career777_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='career fixture save failure'").unwrap();
                client.send(opcode, &decode(&case["Body"]));
                client.send(469, &[]);
                let mut frames = Vec::new();
                for _ in 0..500 {
                    match client.try_frame() {
                        Ok(f) if f[0] == 0 && op(&f) == 402 => break,
                        Ok(f) => frames.push(f),
                        Err(error)
                            if matches!(
                                error.kind(),
                                io::ErrorKind::UnexpectedEof
                                    | io::ErrorKind::ConnectionReset
                                    | io::ErrorKind::ConnectionAborted
                            ) =>
                        {
                            closed = true;
                            break;
                        }
                        Err(error) => panic!("career fault connection {error}"),
                    }
                }
                sql.query_drop("DROP TRIGGER career777_fault").unwrap();
                assert_eq!(closed, case["Closed"].as_bool().unwrap());
                frames
            } else {
                let mut frames = career_barrier(&mut client, opcode, &decode(&case["Body"]), 1);
                let barrier = frames.pop().unwrap();
                assert_eq!(&barrier[..3], &[0, 146, 1]);
                frames
            };
            compare_list(&actual, &case["Frames"], name);
            let after = snapshot(&mut sql);
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                case["After"]["Revision"].as_i64().unwrap()
                    - case["Before"]["Revision"].as_i64().unwrap()
            );
            let new_world: Value =
                serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
            let expected: Value =
                serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
            assert_eq!(new_world, expected, "actual career world {name}");
            for field in ["Accounts", "Documents"] {
                assert_eq!(
                    before[field], after[field],
                    "unrelated physical {field} {name}"
                );
            }
            verify_characters(&before, &case["Before"], name);
            verify_characters(&after, &case["After"], name);
            if case["Success"] != true {
                assert_eq!(
                    before, after,
                    "rejected career must preserve physical state"
                );
            }
            evidence
                .push(json!({"Label":name,"Frames":encode(&actual),"Before":before,"After":after}));
            eprintln!("verified career request {name}");
        }
        if !closed {
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
        }
        drop(client);
        drop(game);
        drop(auth);
    }
    assert_eq!(evidence.len(), 12);
    std::fs::write(std::env::var("RUST_CAREER777_EVIDENCE").unwrap(),serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":evidence})).unwrap()).unwrap();
    println!("NATIVE_CAREER777_PASS cases=12 ordinary-warm=true fresh-relogin=true");
}
