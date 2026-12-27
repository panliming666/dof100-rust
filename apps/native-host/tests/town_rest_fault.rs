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
fn ack(frames: &[Vec<u8>], opcode: u16) {
    let f = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == opcode)
        .unwrap();
    assert_eq!(f[16], 1)
}
fn rest(s: &Value, id: i64) -> i64 {
    state(s, id)["town_rest_seconds"].as_i64().unwrap_or(0)
}
fn inspect_cache(cache: Option<&dof100_native_host::town_rest::TownRestCache>, source: &Value) {
    let actual = serde_json::to_value(cache).unwrap();
    if source.is_null() {
        assert!(actual.is_null());
        return;
    }
    for k in ["Character", "LeftMs", "Running", "Display"] {
        assert_eq!(actual[k], source[k], "rest cache {k}")
    }
}
fn frame_for(p: &dof100_native_host::town_entry::EntryPacket) -> Vec<u8> {
    dof100_wire::encode_native_server_packet(
        dof100_wire::MessageKey {
            class: p.class,
            opcode: p.opcode,
        },
        0,
        &p.body,
        p.compressed,
    )
    .unwrap()
}
#[test]
#[ignore = "actual original/native rest publication failure boundaries plus TCP RST; Actions only"]
fn source_town_rest_fault() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_REST_FAULT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_TOWN_REST_FAULT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_rest_fault_rust_")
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

    use dof100_native_host::{
        guild::GuildRuntime,
        room_loading::RoomRuntime,
        selection_session::{RequestedRoster, SelectionContext, SelectionSessionState},
        store::{StoreError, TownRestOperation},
        town_rest::{self, TownRestCache, TownRestClock, TownRestContext},
        town_rest_session,
    };
    let mut boundaries = Vec::new();
    for e in source["Boundaries"].as_array().unwrap() {
        let id = e["Role"].as_u64().unwrap() as u16;
        let index = e["Index"].as_u64().unwrap() as usize;
        let (snap, all) = store
            .account_snapshot_with_all_characters("tcp_account")
            .unwrap();
        let row = snap.characters.iter().find(|r| r.id == id).unwrap();
        let requested = RequestedRoster::from_physical(&snap, row).unwrap();
        let guild = GuildRuntime::default();
        let state = SelectionSessionState {
            snapshot: snap,
            selected: None,
            runtime: RoomRuntime {
                phase: "Roster".to_owned(),
                ..Default::default()
            },
            adventure: None,
            auction: None,
            guild_circles: Value::Null,
            scene_guild: 0,
            scene_circle: 0,
            arad_refresh_at: 0,
            entry_quest_sync_pending: false,
        };
        let ctx = SelectionContext {
            target: id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let before = snapshot(&mut sql);
        let mut cache: Option<TownRestCache> = None;
        let mut frames = Vec::new();
        let mut failed = None;
        let mut stage = None;
        let result = dof100_native_host::selection_session::execute_requested(
            &store,
            state,
            &ctx,
            &requested,
            || (clock.wall / 1000) as i64,
            |publication, _| {
                for packet in publication.packets {
                    if town_rest_session::selection_full_profile(publication.stage, &packet) {
                        cache = town_rest_session::profile(
                            publication.state.selected.as_ref(),
                            &publication.state.runtime.phase,
                            cache.as_ref(),
                            clock.now(),
                            true,
                        )?;
                    }
                    if packet.class == 0 && packet.opcode == 2 {
                        let f = frame_for(&packet);
                        if frames.len() == index {
                            failed = Some(f);
                            stage = Some(publication.stage);
                            return Err(StoreError::Unavailable);
                        }
                        frames.push(f);
                    }
                }
                Ok(())
            },
        );
        assert!(
            result.close_transport,
            "actual native selection publisher closed"
        );
        let failed = failed.unwrap();
        compare_frame(&failed, &e["FailedFrame"]);
        let expected = e["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len());
        for (a, b) in frames.iter().zip(expected) {
            compare_frame(a, b)
        }
        inspect_cache(cache.as_ref(), &e["Cache"]);
        let after = snapshot(&mut sql);
        assert_eq!(rest(&after, i64::from(id)), 600);
        boundaries.push(json!({"Index":index,"Role":id,"Before":before,"After":after,"Frames":frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"FailedFrame":STANDARD.encode(&failed),"Cache":cache,"Stage":format!("{:?}",stage.unwrap())}));
    }
    // The direct original source failed N4 boundary uses the same physical
    // store and pre-publication cache routine as the real native dispatch.
    let mut c = connect(auth_address, address, &source["Sessions"][0]);
    let frames = c.exchange(4, &[5, 0]);
    ack(&frames, 4);
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 0 && op(f) == 4 && f[16] == 50)
    );
    c.exchange(7, &[]);
    let e = &source["Natural"];
    let id = e["Role"].as_i64().unwrap();
    let snap = store.account_snapshot("tcp_account").unwrap();
    let row = snap
        .characters
        .iter()
        .find(|r| i64::from(r.id) == id)
        .unwrap();
    let mut old = town_rest::reset(row, 600, true, 1000);
    old.display = 50;
    let context = TownRestContext {
        phase: "Town",
        current_owner: true,
        clock: TownRestClock {
            current_tick: 601100,
            reset_tick: 601100,
        },
        now: (clock.wall / 1000) as i64,
        store_ok: true,
    };
    let before = snapshot(&mut sql);
    let mut step = town_rest_session::prepare_step(
        &store,
        &snap,
        row,
        Some(&old),
        TownRestOperation::Update,
        &context,
    )
    .unwrap();
    step.before_publish(601100);
    let at_send = step
        .cache_at_send(row, Some(&old), TownRestOperation::Update, &context)
        .unwrap();
    inspect_cache(at_send.as_ref(), &e["AfterCache"]);
    assert_eq!(step.packets.len(), 1);
    let failed = frame_for(&step.packets[0]);
    compare_frame(&failed, &e["FailedFrame"]);
    // Inject failed N4: do not call after_publish; the real SQL clear stays.
    let after = snapshot(&mut sql);
    assert_eq!((rest(&before, id), rest(&after, id)), (600, 0));
    let natural = json!({"Role":id,"Before":before,"After":after,"BeforeCache":old,"AfterCache":at_send,"FailedFrame":STANDARD.encode(&failed)});
    // Actual native TCP RST while zero persistence blocks, after direct N402.
    let e = &source["Reset"];
    let id = e["Role"].as_i64().unwrap();
    let frames = c.exchange(4, &[4, 0]);
    ack(&frames, 4);
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 0 && op(f) == 4 && f[16] == 50)
    );
    // The first C637 ACK precedes its own common post-dispatch.
    // An independently authenticated unselected socket completing a command
    // proves the serialized native command gate has completed that previous
    // post before advancing the first role's test timer.
    assert_eq!(source["Sessions"].as_array().unwrap().len(), 3);
    let mut barrier = connect(auth_address, address, &source["Sessions"][1]);
    let barrier_frames = barrier.exchange(469, &[]);
    let expected_barrier = e["BarrierFrames"].as_array().unwrap();
    assert_eq!(barrier_frames.len(), 1);
    assert_eq!(barrier_frames.len(), expected_barrier.len());
    assert_eq!((barrier_frames[0][0], op(&barrier_frames[0])), (0, 402));
    for (actual, expected) in barrier_frames.iter().zip(expected_barrier) {
        compare_frame(actual, expected);
    }
    let before = snapshot(&mut sql);
    assert_eq!(rest(&before, id), 600);
    let old = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    let next = "CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    sql.query_drop(format!("CREATE TRIGGER rest_fault_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN DO SLEEP(2); END IF; END")).unwrap();
    clock.age(clock.now(), 600100);
    c.send(469, &[]);
    let notice = c.frame();
    compare_frame(&notice, &e["Notice"]);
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
    sql.query_drop("DROP TRIGGER rest_fault_delay").unwrap();
    let after = snapshot(&mut sql);
    assert_eq!((rest(&before, id), rest(&after, id)), (600, 0));
    let mut back = connect(auth_address, address, &source["Sessions"][2]);
    let selected = back.exchange(4, &[4, 0]);
    ack(&selected, 4);
    let probe = back.exchange(469, &[]);
    assert!(
        !selected
            .iter()
            .chain(&probe)
            .any(|f| f[0] == 0 && op(f) == 4)
    );
    let again = snapshot(&mut sql);
    assert_eq!(rest(&again, id), 0);
    back.exchange(7, &[]);
    drop(back);
    drop(barrier);
    drop(game);
    drop(auth);
    let reset = json!({"Role":id,"Before":before,"After":after,"Reconnect":again,"Notice":STANDARD.encode(&notice),"BarrierFrames":barrier_frames.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"Frames":[],"Blocked":blocked});
    assert_eq!(boundaries.len(), 4);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Boundaries":boundaries,"Natural":natural,"Reset":reset});
    std::fs::write(
        std::env::var("RUST_TOWN_REST_FAULT_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_REST_FAULT_PASS boundaries=4 natural=1 reset=1");
}
