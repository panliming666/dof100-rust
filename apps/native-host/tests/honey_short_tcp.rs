use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::Arc,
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
        self.stream
            .write_all(&packet)
            .unwrap_or_else(|_| panic!("isolated local send failed"));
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
    assert!(snapshot(sql) == *initial, "exact original physical seed");
}
fn connect(auth_address: SocketAddr, game_address: SocketAddr, source: &Value) -> Client {
    let index = source["Index"].as_u64().unwrap();
    assert!(index <= 1);
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var(if index == 0 {
        "CN100_TEST_GAME_MAC"
    } else {
        "CN100_TEST_GAME_MAC2"
    })
    .unwrap();
    assert!(
        source["Account"] == account,
        "expected generated fixture identity"
    );
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    let reply = http_login(auth_address, &body);
    assert!(
        reply == decode(&source["Response"]),
        "actual synthetic HTTP login"
    );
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
    report.extend_from_slice(mac.as_bytes());
    client.send(585, &report);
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
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    client
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap()
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sample {
    through: i64,
    day: i64,
    elapsed: i64,
    days: i64,
    daily: i64,
    period: i64,
    revision: i64,
}

fn book(sql: &mut Conn, owner: &str) -> Sample {
    let saved: Option<(i64, String)> = sql
        .query_first(
            "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",
        )
        .unwrap();
    let (revision, raw) = saved.unwrap_or((0, "{}".to_owned()));
    let doc: Value = serde_json::from_str(&raw).unwrap();
    assert!(
        doc.get("Mails")
            .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
    );
    let value = &doc["Festivals"][owner]["HoneyTime"];
    if value.is_null() {
        return Sample {
            through: 0,
            day: -1,
            elapsed: 0,
            days: 0,
            daily: 0,
            period: 0,
            revision,
        };
    }
    assert!(value["DailyRecipients"].is_null() && value["PeriodRecipients"].is_null());
    let get = |key| value[key].as_i64().unwrap();
    let sample = Sample {
        through: get("Through"),
        day: get("Day"),
        elapsed: get("Elapsed"),
        days: get("Days"),
        daily: get("DailyTaken"),
        period: get("PeriodTaken"),
        revision,
    };
    assert!(
        (0..1_800_000).contains(&sample.elapsed)
            && sample.days == 0
            && sample.daily == 0
            && sample.period == 0
    );
    sample
}

fn unrelated(sql: &mut Conn) -> Value {
    let mut value = snapshot(sql);
    value["Documents"]
        .as_array_mut()
        .unwrap()
        .retain(|doc| doc["Key"] != "auction-mailbox");
    value
}

fn query(client: &mut Client, sql: &mut Conn, owner: &str, open: bool) -> Sample {
    let mut body = 313u32.to_le_bytes().to_vec();
    body.extend(0u32.to_le_bytes());
    let frames = client.exchange(680, &body);
    let replies: Vec<_> = frames
        .iter()
        .filter(|frame| frame[0] == 1 && op(frame) == 680)
        .collect();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0][16], u8::from(open));
    let windows: Vec<_> = frames
        .iter()
        .filter(|frame| frame[0] == 0 && op(frame) == 1198)
        .collect();
    let value = book(sql, owner);
    if open {
        assert!(!windows.is_empty(), "missing short Honey window");
        let window = windows.last().unwrap();
        assert_eq!(window.len(), 68);
        assert_eq!(
            i32::from_le_bytes(window[16..20].try_into().unwrap()),
            (value.elapsed / 1000) as i32
        );
        assert!(
            window[20..].iter().all(|&v| v == 0),
            "non-temporal short window fields"
        );
    } else {
        assert!(windows.is_empty(), "closed Honey window emitted");
    }
    value
}

fn same_day(a: &Sample, b: &Sample) {
    if a.day >= 0 {
        assert_eq!(a.day, b.day, "short fixture crossed service day");
    }
}

fn advanced(before: &Sample, after: &Sample, since: i64) {
    same_day(before, after);
    assert!(
        after.elapsed > before.elapsed
            && after.through > before.through
            && after.elapsed - before.elapsed <= now() - since + 1000,
        "real elapsed not bounded"
    );
}

fn toggle(path: &std::path::Path, enabled: bool) {
    let control = ActivityControl::new(path);
    let old = control.read().unwrap();
    let changes: Vec<_> = old
        .events
        .iter()
        .cloned()
        .map(|mut e| {
            e.enabled = enabled && e.id == 313;
            e
        })
        .collect();
    control
        .update_validated(old.revision, true, &changes, |next| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(next).map_err(io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
}

fn select(client: &mut Client, slot: u8) {
    let selected = client.exchange(4, &[slot, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let heartbeat = client.exchange(1715, &[0; 16]);
    // Same already verified ordinary public Town entry fixture as the source.
    let mut area = vec![0; 20];
    area[..4].copy_from_slice(&38u32.to_le_bytes());
    area[5..7].copy_from_slice(&622u16.to_le_bytes());
    area[7..9].copy_from_slice(&196u16.to_le_bytes());
    area[9] = 5;
    let town = client.exchange(36, &area);
    // The heartbeat ACK precedes source entry-sync/pulse notifications.
    let post_ack = client.probe();
    assert!(
        selected
            .iter()
            .chain(&heartbeat)
            .chain(&town)
            .chain(&post_ack)
            .any(|f| f[0] == 0 && op(f) == 1198),
        "missing ready Honey window"
    );
}

fn exit(mut client: Client) {
    client.probe();
    client.send(3, &[0]);
    let frame = client.frame();
    assert!(frame[0] == 1 && op(&frame) == 3, "clean own logout");
    drop(client);
}

#[test]
#[ignore = "requires isolated source and native local servers"]
fn source_honey_short() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_HONEY_SHORT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 9);
    let database = std::env::var("RUST_HONEY_SHORT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_honey_short_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);

    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let entries = source["Entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let path = std::path::PathBuf::from(std::env::var("CSHARP_HONEY_SHORT_JSON").unwrap())
        .with_file_name("honey-activities.json");
    std::fs::write(&path, source["Settings"].to_string()).unwrap();
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(SystemHostClock),
        Some(path.clone()),
    )
    .unwrap();

    assert_eq!(book(&mut sql, &owner).elapsed, 0);
    let mut client = connect(auth_address, address, &entries[0]);
    select(&mut client, 0);
    let start = query(&mut client, &mut sql, &owner, true);
    let other = unrelated(&mut sql);
    let since = now();
    std::thread::sleep(Duration::from_millis(1200));
    let earned = query(&mut client, &mut sql, &owner, true);
    advanced(&start, &earned, since);
    assert!(
        unrelated(&mut sql) == other,
        "unrelated persistent state changed"
    );
    let since = now();
    std::thread::sleep(Duration::from_millis(250));
    let repeat = query(&mut client, &mut sql, &owner, true);
    advanced(&earned, &repeat, since);

    toggle(&path, false);
    std::thread::sleep(Duration::from_millis(1100));
    let off = query(&mut client, &mut sql, &owner, false);
    assert_eq!(off, repeat);
    toggle(&path, true);
    let resumed = query(&mut client, &mut sql, &owner, true);
    assert_eq!(resumed, off);
    let since = now();
    std::thread::sleep(Duration::from_millis(1100));
    let more = query(&mut client, &mut sql, &owner, true);
    advanced(&resumed, &more, since);
    sql.query_drop("CREATE TRIGGER synthetic_honey_short_rollback BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Honey rollback'").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let rejected = query(&mut client, &mut sql, &owner, true);
    sql.query_drop("DROP TRIGGER synthetic_honey_short_rollback")
        .unwrap();
    assert_eq!(rejected, more);
    let retry = query(&mut client, &mut sql, &owner, true);
    advanced(&more, &retry, more.through);

    exit(client);
    std::thread::sleep(Duration::from_millis(150));
    let left = book(&mut sql, &owner);
    std::thread::sleep(Duration::from_millis(2500));
    let returned_at = now();
    let mut client = connect(auth_address, address, &entries[1]);
    select(&mut client, 1);
    let resumed = query(&mut client, &mut sql, &owner, true);
    same_day(&left, &resumed);
    assert!(
        resumed.elapsed >= left.elapsed
            && resumed.elapsed - left.elapsed <= now() - returned_at + 1000,
        "offline elapsed credited"
    );
    let since = now();
    std::thread::sleep(Duration::from_millis(1200));
    let after = query(&mut client, &mut sql, &owner, true);
    advanced(&resumed, &after, since);
    exit(client);
    drop(game);
    drop(auth);
    assert_eq!(after.days, 0);
    assert_eq!(after.daily, 0);
    assert_eq!(after.period, 0);
    println!("NATIVE_HONEY_SHORT_PASS cases=9");
}
