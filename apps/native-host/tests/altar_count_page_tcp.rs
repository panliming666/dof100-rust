use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_movement::{TownMovementContext, plan},
};
use dof100_wire::{MessageKey, NativeServerWriter};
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
    eprintln!("altar display connect {}", source["Label"]);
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
fn session<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Label"] == label)
        .unwrap()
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
fn character(p: &Value, id: u16) -> CharacterRecord {
    p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
}
#[test]
#[ignore = "original own altar count page actual C15 and SQL/TCP, Actions only"]
fn source_altar_count_page_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ALTAR_COUNT_PAGE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_ALTAR_COUNT_PAGE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_altar_count_page_rust_")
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
    let now = source["Cases"][0]["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    clock.0.store(now, Ordering::SeqCst);
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_ALTAR_COUNT_PAGE_EVIDENCE").unwrap())
            .with_file_name("altar-count-page-settings.json");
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
    let cases = source["Cases"].as_array().unwrap();
    let preludes = source["Preludes"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    assert_eq!(preludes.len(), 12);
    let mut observations = Vec::new();
    let mut case_index = 0;
    let mut prelude_index = 0;
    let mut frames_total = 0;
    for (slot, label) in [
        (0u16, "slot-0"),
        (1, "slot-1"),
        (2, "slot-2"),
        (3, "slot-3"),
        (4, "slot-4"),
        (3, "rejoin"),
    ] {
        let mut client = connect(auth_addr, game_addr, session(&source, label));
        let select = client.exchange(4, &slot.to_le_bytes());
        assert!(select.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        let _ = client.exchange(1715, &[]);
        let scene = client.exchange(36, &decode(&source["TownBody"]));
        prelude(&scene, &preludes[prelude_index], slot, 0);
        prelude_index += 1;
        if label == "slot-3" {
            let e = &cases[case_index];
            assert_eq!(e["Name"], "ordinary-outside-altar");
            frames_total += query(&mut client, &mut sql, &clock, e, &mut observations);
            case_index += 1;
        }
        let scene = client.exchange(36, &decode(&source["AltarBody"]));
        prelude(&scene, &preludes[prelude_index], slot, 5);
        prelude_index += 1;
        for _ in 0..if label == "rejoin" { 1 } else { 2 } {
            let e = &cases[case_index];
            assert_eq!(e["Slot"].as_u64().unwrap(), u64::from(slot));
            assert_eq!(e["AtAltar"], true);
            frames_total += query(&mut client, &mut sql, &clock, e, &mut observations);
            case_index += 1;
        }
        client.exchange(7, &[]);
        drop(client);
    }
    assert_eq!(case_index, cases.len());
    assert_eq!(prelude_index, preludes.len());
    // The source boundaries invoke the original normal C15 dispatcher with a
    // WriteAsync fault. Here the already installed movement plan and original
    // native writer are tested at exactly the two same publication boundaries.
    let boundaries = source["Boundaries"].as_array().unwrap();
    assert_eq!(boundaries.len(), 2);
    for b in boundaries {
        let before = snapshot(&mut sql);
        let id = b["Role"].as_u64().unwrap() as u16;
        let row = character(&before, id);
        let original = character(&b["Before"], id);
        assert_eq!(row.account_id, original.account_id);
        assert_eq!(row.level, original.level);
        same_counts(&row, &original);
        let owner_snapshot = store.account_snapshot(&row.account_id).unwrap();
        let r = &b["BeforeRuntime"];
        let runtime = RoomRuntime {
            phase: "Town".to_owned(),
            town: 38,
            area: 5,
            x: r["X"].as_i64().unwrap() as i32,
            y: r["Y"].as_i64().unwrap() as i32,
            dir: r["Dir"].as_u64().unwrap() as u8,
            backpack_init_sent: r["BackpackInitSent"].as_bool().unwrap(),
            in_login_room: r["InLoginRoom"].as_bool().unwrap(),
            ..Default::default()
        }
        .movement_view();
        let context = TownMovementContext {
            current_owner: true,
            now: b["Now"].as_i64().unwrap() / 1000,
            tick: 0,
            runtime: &runtime,
        };
        let projected = plan(&owner_snapshot, Some(&row), 15, &[], &context).unwrap();
        assert_eq!(projected.character, Some(row));
        assert_eq!(projected.runtime, runtime);
        let fail = b["FaultAt"].as_u64().unwrap() as usize;
        assert_eq!(fail, b["Index"].as_u64().unwrap() as usize + 3);
        let mut writer = NativeServerWriter::new(FaultWriter {
            fail,
            attempted: Vec::new(),
            prefix: Vec::new(),
        });
        let mut failure = false;
        for packet in projected.packets {
            if writer
                .write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
                .is_err()
            {
                failure = true;
                break;
            }
        }
        assert!(failure && writer.failed());
        let writer = writer.into_inner();
        assert_eq!(writer.attempted.len(), fail + 1);
        compare(&writer.prefix, &b["Frames"], "exact original fault prefix");
        compare_frame(writer.attempted.last().unwrap(), &b["FailedFrame"]);
        let after = snapshot(&mut sql);
        assert_eq!(before, after, "failed read-only publication cannot write");
        observations.push(json!({"Boundary":b["Index"],"NativeBefore":before,"NativeAfter":after,"Prefix":enc(&writer.prefix),"Attempted":enc(&writer.attempted)}));
    }
    game.stop();
    auth.stop();
    std::fs::write(
        std::env::var("RUST_ALTAR_COUNT_PAGE_EVIDENCE").unwrap(),
        serde_json::to_vec_pretty(&json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Observations":observations,"Complete":true})).unwrap(),
    )
    .unwrap();
    println!(
        "NATIVE_ALTAR_COUNT_PAGE_PASS cases={case_index} frames={frames_total} boundaries=2 TCP=actual SQL=actual writer=component"
    );
}
fn same_counts(a: &CharacterRecord, b: &CharacterRecord) {
    let a = a.state().unwrap();
    let b = b.state().unwrap();
    for field in [
        "altar_entry_day",
        "infinite_altar_entries",
        "ultimate_altar_entries",
    ] {
        assert_eq!(a.get(field), b.get(field), "original own count {field}");
    }
}
fn prelude(frames: &[Vec<u8>], source: &Value, slot: u16, area: u16) {
    assert_eq!(source["Slot"].as_u64().unwrap(), u64::from(slot));
    assert_eq!(source["Area"].as_u64().unwrap(), u64::from(area));
    let scene = frames
        .iter()
        .filter(|f| matches!(op(f), 23 | 24))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(scene.len(), 2, "actual normal Town C36 area {area}");
    compare(&scene, &source["Frames"], "ordinary legal area scene");
}
fn query(
    client: &mut Client,
    sql: &mut Conn,
    clock: &Clock,
    e: &Value,
    observations: &mut Vec<Value>,
) -> usize {
    clock.0.store(e["Now"].as_u64().unwrap(), Ordering::SeqCst);
    let before = snapshot(sql);
    let frames = client.exchange(15, &decode(&e["Body"]));
    let after = snapshot(sql);
    assert_eq!(before, after, "C15 own display changes no physical rows");
    let id = e["Role"].as_u64().unwrap() as u16;
    let actual = character(&before, id);
    let source = character(&e["Before"], id);
    assert_eq!(actual.account_id, source.account_id);
    assert_eq!(actual.level, source.level);
    same_counts(&actual, &source);
    compare(&frames, &e["Frames"], e["Name"].as_str().unwrap());
    observations.push(json!({"Case":e["Name"],"NativeBefore":before,"NativeAfter":after,"NativeFrames":enc(&frames)}));
    frames.len()
}
struct FaultWriter {
    fail: usize,
    attempted: Vec<Vec<u8>>,
    prefix: Vec<Vec<u8>>,
}
impl Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempted.push(bytes.to_vec());
        if self.attempted.len() - 1 == self.fail {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "fixture original altar display output failure",
            ));
        }
        self.prefix.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
