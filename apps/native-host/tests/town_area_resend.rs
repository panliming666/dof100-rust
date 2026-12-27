use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

use std::{
    io::{self, Read, Write},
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
    fn packet(&mut self, opcode: u16, body: &[u8]) -> Vec<u8> {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        packet
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let packet = self.packet(opcode, body);
        self.stream.write_all(&packet).unwrap();
    }
    fn send_pair(&mut self, a: u16, x: &[u8], b: u16, y: &[u8]) {
        let mut packet = self.packet(a, x);
        packet.extend(self.packet(b, y));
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

fn area(town: u32, region: u8, x: u16, y: u16) -> Vec<u8> {
    let mut b = vec![0; 20];
    b[..4].copy_from_slice(&town.to_le_bytes());
    b[4] = region;
    b[5..7].copy_from_slice(&x.to_le_bytes());
    b[7..9].copy_from_slice(&y.to_le_bytes());
    b[9] = 5;
    b
}
fn movement(x: u16, y: u16, dir: u8) -> Vec<u8> {
    let mut b = vec![0; 7];
    b[..2].copy_from_slice(&x.to_le_bytes());
    b[2..4].copy_from_slice(&y.to_le_bytes());
    b[4] = dir;
    b
}
fn ack(frames: &[Vec<u8>], opcode: u16) {
    let f = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == opcode)
        .unwrap();
    assert_eq!(f[16], 1)
}
fn compare_all(frames: &[Vec<u8>], expected: &Value, name: &str) -> Vec<String> {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        frames.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expected.iter().map(|f| op(&decode(f))).collect::<Vec<_>>(),
        "{name} opcodes"
    );
    for (a, b) in frames.iter().zip(expected) {
        compare_frame(a, b)
    }
    frames.iter().map(|f| STANDARD.encode(f)).collect()
}
fn case(c: &mut Client, sql: &mut Conn, source: &Value, name: &str) -> Value {
    let e = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["Name"] == name)
        .unwrap();
    let before = snapshot(sql);
    let frames = c.exchange(132, &decode(&e["Body"]));
    let after = snapshot(sql);
    assert_eq!(before, after, "C132 must not change physical state: {name}");
    json!({"Name":name,"Before":before,"After":after,"Frames":compare_all(&frames,&e["Frames"],name)})
}
fn runtime(v: &Value) -> dof100_native_host::room_loading::RoomRuntime {
    let read = |k: &str| v[k].as_i64().unwrap();
    dof100_native_host::room_loading::RoomRuntime {
        phase: v["Phase"].as_str().unwrap().to_owned(),
        town: read("Town") as u32,
        area: read("Area") as u32,
        x: read("X") as i32,
        y: read("Y") as i32,
        dir: read("Dir") as u8,
        dungeon_id: read("DungeonId") as u32,
        map_id: read("MapId") as u32,
        room: read("Room") as i32,
        backpack_init_sent: v["BackpackInitSent"].as_bool().unwrap(),
        in_login_room: v["InLoginRoom"].as_bool().unwrap(),
        ..Default::default()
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
#[ignore = "actual Source/native C132 TCP/MySQL and exact send-prefix fault cases; Actions only"]
fn source_town_area_resend() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TOWN_AREA_RESEND_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_TOWN_AREA_RESEND_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_area_resend_rust_")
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
        None,
    )
    .unwrap();

    let mut cases = Vec::new();
    let mut c = connect(auth_address, address, &source["Sessions"][0]);
    for name in ["roster-empty", "roster-wrong-length"] {
        cases.push(case(&mut c, &mut sql, &source, name))
    }
    c.send(4, &[0, 0]);
    c.send(132, &[0xaa]);
    c.send(637, &[]);
    let all = c.until_barrier();
    ack(&all, 4);
    assert_eq!(all.iter().filter(|f| op(f) == 23).count(), 2);
    assert_eq!(all.iter().filter(|f| op(f) == 24).count(), 2);
    let at = all.iter().rposition(|f| op(f) == 23).unwrap();
    let pipeline = json!({"Frames":compare_all(&all[at..],&source["Pipeline"]["Frames"],"pipeline"),"All":all.iter().map(|f|STANDARD.encode(f)).collect::<Vec<_>>(),"After":snapshot(&mut sql)});
    for name in ["private-empty", "private-short", "private-long"] {
        cases.push(case(&mut c, &mut sql, &source, name))
    }
    {
        let mut duplicate = connect(auth_address, address, &source["Sessions"][1]);
        let before = snapshot(&mut sql);
        duplicate.send_pair(4, &[0, 0], 132, &[1, 2]);
        let mut end = [0];
        match duplicate.stream.read(&mut end) {
            Ok(0) => {}
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            other => panic!("duplicate selection must retire before queued C132: {other:?}"),
        }
        let after = snapshot(&mut sql);
        assert_eq!(before, after);
        let e = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["Name"] == "duplicate-queued-retired")
            .unwrap();
        cases.push(json!({"Name":"duplicate-queued-retired","Before":before,"After":after,"Frames":compare_all(&[],&e["Frames"],"duplicate-queued-retired")}));
    }
    c.exchange(1715, &[]);
    c.exchange(36, &area(38, 0, 622, 196));
    cases.push(case(&mut c, &mut sql, &source, "public-empty"));
    c.exchange(35, &movement(650, 210, 2));
    cases.push(case(&mut c, &mut sql, &source, "public-moved"));
    let mut peer = connect(auth_address, address, &source["Sessions"][2]);
    ack(&peer.exchange(4, &[0, 0]), 4);
    peer.exchange(36, &area(38, 0, 630, 200));
    c.probe();
    peer.probe();
    cases.push(case(&mut c, &mut sql, &source, "public-peer-reload"));
    let before = snapshot(&mut sql);
    let peer_frames = peer.probe();
    let after = snapshot(&mut sql);
    assert_eq!(before, after);
    let e = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["Name"] == "peer-no-duplicate")
        .unwrap();
    cases.push(json!({"Name":"peer-no-duplicate","Before":before,"After":after,"Frames":compare_all(&peer_frames,&e["Frames"],"peer-no-duplicate")}));
    cases.push(case(&mut c, &mut sql, &source, "public-peer-repeat"));
    c.exchange(36, &area(38, 2, 300, 250));
    peer.probe();
    ack(&c.exchange(16, &[3, 0, 0, 0, 0]), 16);
    cases.push(case(&mut c, &mut sql, &source, "dungeon-select"));
    ack(&c.exchange(16, &[3, 0, 0, 0, 0]), 16);
    ack(&c.exchange(37, &[]), 37);
    cases.push(case(&mut c, &mut sql, &source, "dungeon-loaded"));
    cases.push(case(&mut c, &mut sql, &source, "dungeon-resend-repeat"));
    ack(&c.exchange(16, &[3, 0, 0, 0, 0]), 16);
    c.exchange(7, &[]);
    cases.push(case(&mut c, &mut sql, &source, "after-C7"));
    peer.exchange(7, &[]);
    let mut boundaries = Vec::new();
    for e in source["Boundaries"].as_array().unwrap() {
        ack(&c.exchange(4, &[1, 0]), 4);
        c.exchange(1715, &[]);
        c.exchange(36, &area(38, 1, 450, 234));
        c.exchange(35, &movement(450, 330, 2));
        c.exchange(36, &area(38, 2, 300, 250));
        ack(&c.exchange(16, &[3, 0, 0, 0, 0]), 16);
        let before = snapshot(&mut sql);
        let snap = store.account_snapshot("tcp_account").unwrap();
        let id = e["Role"].as_u64().unwrap() as u16;
        let row = snap.characters.iter().find(|r| r.id == id).unwrap();
        let mut rt = runtime(&e["BeforeRuntime"]);
        let prior = rt.clone();
        let fail = e["Index"].as_u64().unwrap() as usize;
        let mut successful = Vec::new();
        let mut failed = None;
        let result =
            dof100_native_host::town_movement::resend_area(Some(row), &mut rt, true, |packet| {
                let frame = frame_for(packet);
                if successful.len() == fail {
                    failed = Some(frame);
                    return Err(io::Error::other("exact C132 failure"));
                }
                successful.push(frame);
                Ok(())
            });
        assert!(result.is_err());
        assert_eq!(rt, prior);
        let failed = failed.unwrap();
        compare_frame(&failed, &e["FailedFrame"]);
        let after = snapshot(&mut sql);
        assert_eq!(before, after);
        boundaries.push(json!({"Index":fail,"Before":before,"After":after,"BeforeRuntime":prior,"AfterRuntime":rt,"Frames":compare_all(&successful,&e["Frames"],"fault prefix"),"FailedFrame":STANDARD.encode(&failed)}));
        c.exchange(7, &[]);
    }
    let e = &source["Stale"];
    let before = snapshot(&mut sql);
    let snap = store.account_snapshot("tcp_account").unwrap();
    let row = snap
        .characters
        .iter()
        .find(|r| u64::from(r.id) == e["Role"].as_u64().unwrap())
        .unwrap();
    let mut rt = runtime(&e["Runtime"]);
    let prior = rt.clone();
    let mut frames = Vec::new();
    dof100_native_host::town_movement::resend_area(Some(row), &mut rt, false, |p| {
        frames.push(frame_for(p));
        Ok(())
    })
    .unwrap();
    let after = snapshot(&mut sql);
    assert_eq!(before, after);
    assert_eq!(rt, prior);
    let stale = json!({"Frames":compare_all(&frames,&e["Frames"],"retired owner"),"Before":before,"After":after,"Runtime":rt});
    drop(c);
    drop(peer);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 15);
    assert_eq!(boundaries.len(), 2);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Boundaries":boundaries,"Stale":stale,"Pipeline":pipeline});
    std::fs::write(
        std::env::var("RUST_TOWN_AREA_RESEND_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_TOWN_AREA_RESEND_PASS cases=15 boundaries=2 stale=1 pipeline=1");
}
