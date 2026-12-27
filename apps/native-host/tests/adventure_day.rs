use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_progress::ObservedAradCampaignEntropy,
    arad_state::AradAccountState,
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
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
fn owner_snapshot(p: &Value, owner: &str) -> NativeAccountSnapshot {
    let accounts = p["Accounts"].as_array().unwrap();
    let account = accounts
        .iter()
        .map(|r| serde_json::from_str::<AccountRecord>(r.as_str().unwrap()).unwrap())
        .find(|r| r.id == owner)
        .unwrap();
    let characters = p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| serde_json::from_str::<CharacterRecord>(r.as_str().unwrap()).unwrap())
        .filter(|r| r.account_id == owner)
        .collect();
    NativeAccountSnapshot {
        account,
        characters,
        globals: serde_json::from_str(p["Globals"].as_str().unwrap()).unwrap(),
        revision: p["Revision"].as_i64().unwrap(),
    }
}
fn arad(snapshot: &NativeAccountSnapshot) -> AradAccountState {
    AradAccountState::read_native(
        snapshot.globals["AdventureAccounts"][&snapshot.account.id]["AradState"].as_str(),
    )
    .unwrap()
}
fn canonical(mut a: AradAccountState) -> AradAccountState {
    a.campaign.limit_region = 0;
    a.campaign.daily_attributes.clear();
    a.campaign.formation.clear();
    a
}
fn verify_entropy(before: &AradAccountState, after: &AradAccountState, now: i64) {
    let daily = after.campaign.day > before.campaign.day;
    let weekly = after.campaign.week > before.campaign.week;
    let entropy = ObservedAradCampaignEntropy {
        limit_region: daily.then_some(after.campaign.limit_region),
        daily_attributes: if daily {
            after.campaign.daily_attributes.clone()
        } else {
            Default::default()
        },
        formation: if weekly {
            after.campaign.formation.clone()
        } else {
            Default::default()
        },
    };
    assert_eq!(
        dof100_native_host::arad_progress::advance_campaign_observed(
            &before.campaign,
            AradCatalog::pinned().unwrap(),
            now,
            true,
            &entropy
        )
        .unwrap(),
        after.campaign
    );
}
fn arad_body(s: &NativeAccountSnapshot, op: u16, now: i64) -> Vec<u8> {
    let state = arad(s);
    let progress = dof100_native_host::adventure_session::AdventureProgress::read(s, now).unwrap();
    let view = AradOverview {
        state: &state,
        characters: &s.characters,
        team_level: i32::from(progress.level),
        team_coins: progress.coins,
        today: dof100_native_host::journey::service_day(now).unwrap(),
        region: 0,
    };
    if op == 1881 {
        view.progress(AradCatalog::pinned().unwrap())
    } else {
        view.conquest(AradCatalog::pinned().unwrap())
    }
    .unwrap()
}
fn scope(frames: &[Vec<u8>]) -> Vec<Vec<u8>> {
    frames
        .iter()
        .filter(|f| {
            f[0] == 0
                && (matches!(
                    op(f),
                    402 | 733
                        | 1763
                        | 1765
                        | 1331
                        | 707
                        | 708
                        | 1878
                        | 1879
                        | 1880
                        | 1882
                        | 1881
                        | 1883
                        | 1884
                        | 1970
                        | 1969
                ) || op(f) == 13 && f.get(16) == Some(&44))
        })
        .cloned()
        .collect()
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
fn trigger(sql: &mut Conn, owner: &str, stage: &str, delay: bool) {
    assert!(owner.bytes().all(|b| b.is_ascii_lowercase()));
    let expr = |side: &str| {
        if stage == "login" {
            format!("JSON_EXTRACT({side}.globals_json,'$.AdventureAccounts.{owner}.LoginDay')")
        } else {
            let (f, p) = if stage == "challenge" {
                ("ChallengeState", r#"$.Counts."95""#)
            } else {
                ("AradState", "$.Campaign.Day")
            };
            format!(
                "JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.globals_json,'$.AdventureAccounts.{owner}.{f}')),'{p}')"
            )
        }
    };
    sql.query_drop(format!("CREATE TRIGGER adventure_day_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT ({}<=>{}) THEN {} END IF; END",expr("NEW"),expr("OLD"),if delay{"DO SLEEP(2);"}else{"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual adventure day save failure';"})).unwrap();
}
fn compare_scope(
    actual: &[Vec<u8>],
    e: &Value,
    before: &Value,
    after: &Value,
    now: i64,
) -> Vec<String> {
    let owner = e["Account"].as_str().unwrap();
    let expected = e["Frames"].as_array().unwrap();
    let a = scope(actual);
    assert_eq!(
        a.len(),
        expected.len(),
        "{owner} frame prefix {:?} expected {:?}",
        a.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expected.iter().map(|f| op(&decode(f))).collect::<Vec<_>>()
    );
    let s = owner_snapshot(after, owner);
    let src = owner_snapshot(&e["After"], owner);
    if a.iter().any(|f| op(f) == 1969) {
        verify_entropy(&arad(&owner_snapshot(before, owner)), &arad(&s), now);
        verify_entropy(
            &arad(&owner_snapshot(&e["Before"], owner)),
            &arad(&src),
            now,
        );
        assert_eq!(canonical(arad(&s)), canonical(arad(&src)));
    }
    for (f, w) in a.iter().zip(expected) {
        let wanted = decode(w);
        assert_eq!(op(f), op(&wanted));
        if matches!(op(f), 1881 | 1969) {
            assert_eq!(&f[16..], arad_body(&s, op(f), now));
            assert_eq!(&wanted[16..], arad_body(&src, op(f), now));
        } else {
            compare_frame(f, w)
        }
    }
    a.iter().map(|f| STANDARD.encode(f)).collect()
}
fn case(c: &mut Client, sql: &mut Conn, source: &Value, owner: &str, now: i64) -> Value {
    let e = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Account"] == owner)
        .unwrap();
    eprintln!("adventure day {owner}");
    let stage = e["Stage"].as_str().unwrap();
    let before = snapshot(sql);
    if !stage.is_empty() {
        trigger(sql, owner, stage, false);
    }
    let frames = if stage.is_empty() {
        c.exchange(469, &[])
    } else {
        c.send(469, &[]);
        let mut frames = Vec::new();
        loop {
            match c.try_frame() {
                Ok(f) => frames.push(f),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    break;
                }
                Err(e) => panic!("actual source failure prefix not closed: {e}"),
            }
        }
        sql.query_drop("DROP TRIGGER adventure_day_fault").unwrap();
        frames
    };
    let after = snapshot(sql);
    let frames = compare_scope(&frames, e, &before, &after, now);
    json!({"Account":owner,"Stage":stage,"Before":before,"After":after,"Frames":frames})
}
#[test]
#[ignore = "actual source adventure service-day TCP and MySQL; Actions only"]
fn source_adventure_day() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ADVENTURE_DAY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    let database = std::env::var("RUST_ADVENTURE_DAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_adventure_day_rust_")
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
    let config_path =
        std::path::PathBuf::from(std::env::var("RUST_ADVENTURE_DAY_EVIDENCE").unwrap())
            .with_file_name("weekly-settings.json");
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
        Some(config_path.clone()),
    )
    .unwrap();

    let mut clients = std::collections::BTreeMap::new();
    let day_ms = 86400u64 * 1000;
    clock.0.store(now - 7 * day_ms, Ordering::SeqCst);
    for owner in [
        "week",
        "peer",
        "faultlogin",
        "faultchallenge",
        "faultarad",
        "reset",
        "favor",
    ] {
        let mut c = connect(auth_address, address, session(&source, owner));
        select(&mut c, 0);
        clients.insert(owner, c);
        if owner == "peer" {
            let mut b = connect(auth_address, address, session(&source, "peer1"));
            select(&mut b, 1);
            clients.get_mut("peer").unwrap().probe();
            clients.insert("peer1", b);
        }
    }
    clock.0.store(now - day_ms, Ordering::SeqCst);
    let mut daily = connect(auth_address, address, session(&source, "daily"));
    select(&mut daily, 0);
    clients.insert("daily", daily);
    let mut barrier = connect(auth_address, address, session(&source, "barrier"));
    barrier.probe();
    clock.0.store(now, Ordering::SeqCst);
    let mut cases = Vec::new();
    for owner in ["daily", "week"] {
        cases.push(case(
            clients.get_mut(owner).unwrap(),
            &mut sql,
            &source,
            owner,
            (now / 1000) as i64,
        ));
    }
    let before_peer = snapshot(&mut sql);
    cases.push(case(
        clients.get_mut("peer").unwrap(),
        &mut sql,
        &source,
        "peer",
        (now / 1000) as i64,
    ));
    let peer_frames = clients.get_mut("peer1").unwrap().probe();
    let after_peer = snapshot(&mut sql);
    let peer_frames = compare_scope(
        &peer_frames,
        &source["Peer"],
        &before_peer,
        &after_peer,
        (now / 1000) as i64,
    );
    let peer =
        json!({"Account":"peer","Before":before_peer,"After":after_peer,"Frames":peer_frames});
    cases.push(case(
        clients.get_mut("favor").unwrap(),
        &mut sql,
        &source,
        "favor",
        (now / 1000) as i64,
    ));
    let c = clients.get_mut("favor").unwrap();
    c.exchange(7, &[]);
    let reselection = select(c, 0);
    compare_frame(&reselection, &source["Favor"]["Reselect"]);
    compare_frame(&reselection, &source["Favor"]["Entry"]);
    let favor = json!({"Reselect": STANDARD.encode(&reselection)});
    for owner in ["faultlogin", "faultchallenge", "faultarad"] {
        cases.push(case(
            clients.get_mut(owner).unwrap(),
            &mut sql,
            &source,
            owner,
            (now / 1000) as i64,
        ));
    }
    let mut c = clients.remove("reset").unwrap();
    let before = snapshot(&mut sql);
    trigger(&mut sql, "reset", "login", true);
    c.send(469, &[]);
    let notice = c.frame();
    compare_frame(&notice, &source["Reset"]["Notice"]);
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
    sql.query_drop("DROP TRIGGER adventure_day_fault").unwrap();
    let after = snapshot(&mut sql);
    let mut back = connect(auth_address, address, session(&source, "reset-reconnect"));
    select(&mut back, 0);
    let reconnect = snapshot(&mut sql);
    back.exchange(7, &[]);
    drop(back);
    let reset = json!({"Account":"reset","Before":before,"After":after,"Reconnect":reconnect,"Blocked":blocked,"Notice":STANDARD.encode(notice)});
    drop(clients);
    drop(barrier);
    drop(game);
    drop(auth);
    assert_eq!(cases.len(), 7);
    let evidence = json!({"SourceCommit":source["SourceCommit"],"RustCommit":source["RustCommit"],"Complete":true,"Cases":cases,"Reset":reset,"Peer":peer,"Favor":favor});
    std::fs::write(
        std::env::var("RUST_ADVENTURE_DAY_EVIDENCE").unwrap(),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    println!("NATIVE_ADVENTURE_DAY_PASS cases=7 peer=1 reset=1 favor=1");
}
