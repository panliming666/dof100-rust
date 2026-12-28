use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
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
struct Clock(AtomicU64, AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.1.load(Ordering::SeqCst) as i64)
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
struct Client {
    stream: TcpStream,
    outbound: u16,
    account: String,
    last_command: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head).unwrap_or_else(|error| {
            panic!("{} after C{}: {error}", self.account, self.last_command)
        });
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream
            .read_exact(&mut f[16..])
            .unwrap_or_else(|error| {
                panic!(
                    "{} body after C{}: {error}",
                    self.account, self.last_command
                )
            });
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        if opcode != 637 {
            self.last_command = opcode;
        }
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn probe(&mut self) -> Vec<Vec<u8>> {
        self.send(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let f = self.frame();
            if f[0] == 1 && op(&f) == 637 {
                return out;
            }
            out.push(f);
        }
        panic!("native dispatcher barrier not reached")
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.probe()
    }
    fn select_town(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let _ = self.exchange(8, &[]);
        let frames = self.exchange(4, &slot.to_le_bytes());
        let reply = frames.iter().find(|f| f[0] == 1 && op(f) == 4);
        assert!(
            reply.is_some_and(|f| f[16] == 1),
            "selection slot {slot}, reply {:?}",
            reply.map(|f| &f[16..])
        );
        let _ = self.exchange(1715, &[0; 16]);
        let mut area = [0; 20];
        area[..4].copy_from_slice(&38u32.to_le_bytes());
        area[4] = 0;
        area[5..7].copy_from_slice(&622u16.to_le_bytes());
        area[7..9].copy_from_slice(&196u16.to_le_bytes());
        area[9] = 5;
        let _ = self.exchange(36, &area);
        frames
    }
}
fn open(
    auth: &AuthService<NativeMysqlStore>,
    address: SocketAddr,
    account: &str,
    mac: &str,
    now: u64,
) -> (Client, Vec<Vec<u8>>) {
    let password = std::env::var("GAME_FIXTURE_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let login =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert_eq!(auth.login(&login, now).unwrap().status, 200);
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        account: account.to_owned(),
        last_command: 0,
    };
    assert_eq!(&c.frame()[..3], &[1, 1, 0]);
    c.send(585, &[vec![0; 8], mac.as_bytes().to_vec()].concat());
    let _ = c.exchange(8, &[]);
    let selected = c.select_town(0);
    (c, selected)
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

fn encoded(text: &str) -> Vec<u8> {
    let data = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(text)
        .unwrap();
    let mut body = (data.len() as u32).to_le_bytes().to_vec();
    body.extend(data);
    body
}
fn body(frames: &[Vec<u8>], class: u8, opcode: u16) -> Option<&[u8]> {
    frames
        .iter()
        .rfind(|f| f[0] == class && op(f) == opcode)
        .map(|f| &f[16..])
}
fn ack(frames: &[Vec<u8>], opcode: u16, expected: &[u8]) {
    assert_eq!(body(frames, 1, opcode).unwrap(), expected);
}
fn feedback(frames: &[Vec<u8>], case: &Value) {
    if case["Feedback"].is_null() {
        return;
    }
    let raw = decode(&case["Feedback"]);
    let mut text = vec![2];
    text.extend((raw.len() as u32).to_le_bytes());
    text.extend(raw);
    let mut short = text.clone();
    short[0] = 3;
    let actual = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .map(|f| f[16..].to_vec())
        .collect::<Vec<_>>();
    assert_eq!(actual, vec![text, short], "{}", case["Label"]);
}

fn canonical(mut guilds: Value) -> Value {
    for group in guilds["Groups"].as_object_mut().unwrap().values_mut() {
        let mut receipts = group["Extension"]["Receipts"]
            .as_object()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        receipts.sort_by_key(Value::to_string);
        group["Extension"]["Receipts"] = json!(receipts);
    }
    guilds
}
fn physical(store: &NativeMysqlStore, before: i64, case: &Value) {
    let expected: Value = serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(
        canonical(store.world_globals().unwrap()["Guilds"].clone()),
        canonical(expected["Guilds"].clone()),
        "{}",
        case["Label"]
    );
    assert_eq!(
        store.world_revision().unwrap() - before,
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap(),
        "{}",
        case["Label"]
    );
}
fn actual_scene(frames: &[Vec<u8>], view: &Value) {
    assert_eq!(
        body(frames, 0, 127).unwrap(),
        [view["Rank"].as_u64().unwrap() as u8]
    );
    assert_eq!(body(frames, 0, 70).unwrap(), decode(&view["Info"]));
    let scene = body(frames, 0, 2).unwrap();
    let template = include_bytes!("../resources/native-entry/TownUserInfo637.bin");
    let old = u32::from_le_bytes(template[147..151].try_into().unwrap()) as isize;
    let new = u32::from_le_bytes(scene[147..151].try_into().unwrap()) as isize;
    let offset = (536isize + new - old) as usize;
    assert_eq!(
        u32::from_le_bytes(scene[offset..offset + 4].try_into().unwrap()),
        1
    );
    assert_eq!(
        u32::from_le_bytes(scene[offset + 4..offset + 8].try_into().unwrap()),
        view["Circle"].as_u64().unwrap() as u32
    );
}
fn malformed(client: &mut Client, store: &NativeMysqlStore, opcode: u16, request: &[u8]) {
    let before = store.world_revision().unwrap();
    let frames = client.exchange(opcode, request);
    ack(&frames, opcode, &[0, 34, 0]);
    assert!(body(&frames, 0, 127).is_none() && body(&frames, 0, 70).is_none());
    assert_eq!(store.world_revision().unwrap(), before);
}
fn enter_ordinary(client: &mut Client) {
    for (op, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        let _ = client.exchange(op, body);
    }
    let entered = client.exchange(16, &[3, 0, 0, 0, 0]);
    assert!(body(&entered, 1, 16).is_some_and(|p| p.first() == Some(&1)));
    ack(&client.exchange(37, &[]), 37, &[1]);
}
#[test]
#[ignore = "pinned C# guild grade authority and durable receipts; isolated native TCP/MySQL"]
fn source_guild_grade_assignment_permissions_names_and_replay() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_GRADE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_GRADE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_grade_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|id| { id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) })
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
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
            params!{"id"=>account.id,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()}).unwrap();
    let now = source["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now), AtomicU64::new(0)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let _server = NativeGameServer::start_with_clock(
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

    let (owner, _) = open(&auth, address, "rank_owner", "aabbccddee10", now);
    let (deputy, _) = open(&auth, address, "rank_deputy", "aabbccddee11", now);
    let (member, _) = open(&auth, address, "rank_member", "aabbccddee12", now);
    let (peer, _) = open(&auth, address, "rank_peer", "aabbccddee13", now);
    let (other, _) = open(&auth, address, "rank_other", "aabbccddee14", now);
    let mut clients = std::collections::BTreeMap::from([
        ("rank_owner", owner),
        ("rank_deputy", deputy),
        ("rank_member", member),
        ("rank_peer", peer),
        ("rank_other", other),
    ]);
    let mut foreign = vec![99];
    foreign.extend(encoded("RankOther"));
    foreign.push(2);
    malformed(
        clients.get_mut("rank_owner").unwrap(),
        &store,
        126,
        &foreign,
    );
    foreign[0] = 1;
    malformed(
        clients.get_mut("rank_owner").unwrap(),
        &store,
        126,
        &foreign,
    );
    malformed(clients.get_mut("rank_owner").unwrap(), &store, 740, &[2, 0]);
    malformed(
        clients.get_mut("rank_owner").unwrap(),
        &store,
        741,
        &[2, 1, 0, 0, 0, 0xff],
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    let mut replay = None;
    for (index, case) in cases.iter().enumerate() {
        let account = case["Account"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let client = clients.get_mut(account).unwrap();
        let before = store.world_revision().unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER guild_grade_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild grade fault'").unwrap();
        }
        let sequence = client.outbound;
        if index == 11 {
            replay = Some(sequence);
        }
        if matches!(index, 12 | 13) {
            client.outbound = replay.unwrap();
        }
        let frames = client.exchange(opcode, &decode(&case["Body"]));
        if matches!(index, 12 | 13) {
            client.outbound = sequence;
        }
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER guild_grade_fault").unwrap();
        }
        ack(&frames, opcode, &decode(&case["Ack"]));
        feedback(&frames, case);
        physical(&store, before, case);
        if case["Success"].as_bool().unwrap() {
            actual_scene(&frames, &case["Views"][account]);
        } else {
            assert!(body(&frames, 0, 127).is_none());
        }
        for (&name, peer) in &mut clients {
            if name == account {
                continue;
            }
            let frames = peer.probe();
            if case["Success"].as_bool().unwrap() && name != "rank_other" {
                actual_scene(&frames, &case["Views"][name]);
            } else {
                assert!(
                    body(&frames, 0, 127).is_none(),
                    "case {} recipient {name}",
                    case["Label"]
                );
            }
        }
    }
    let mut deputy = clients.remove("rank_deputy").unwrap();
    let _ = deputy.exchange(7, &[]);
    drop(deputy);
    let (mut deputy, _) = open(&auth, address, "rank_deputy", "aabbccddee11", now);
    let current = deputy.exchange(74, &[]);
    let expected = &cases[17]["Views"]["rank_deputy"];
    assert_eq!(body(&current, 0, 70).unwrap(), decode(&expected["Info"]));
    let before = store.world_revision().unwrap();
    let denied = deputy.exchange(154, &encoded("仍然无权"));
    ack(&denied, 154, &[0, 106, 0]);
    assert_eq!(store.world_revision().unwrap(), before);
    enter_ordinary(clients.get_mut("rank_owner").unwrap());
    for client in clients.values_mut() {
        let _ = client.probe();
    }
    let _ = deputy.probe();
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let inputs = source["GuardInputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 3);
    for case in inputs {
        assert_eq!(case["Success"], true);
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let frames = clients
            .get_mut("rank_owner")
            .unwrap()
            .exchange(opcode, &decode(&case["Body"]));
        ack(&frames, opcode, &[0, 34, 0]);
        assert!(body(&frames, 0, 127).is_none() && body(&frames, 0, 70).is_none());
        for (name, client) in &mut clients {
            if *name != "rank_owner" {
                let frames = client.probe();
                assert!(body(&frames, 0, 127).is_none() && body(&frames, 0, 70).is_none());
            }
        }
        let frames = deputy.probe();
        assert!(body(&frames, 0, 127).is_none() && body(&frames, 0, 70).is_none());
        assert_eq!(store.world_revision().unwrap(), before);
        assert!(store.world_globals().unwrap() == globals);
    }
    println!(
        "GUILD_GRADE_NATIVE_PASS cases=20 source-authority=true durable-replay=true current-binding=true sender_town=true guard_inputs=3"
    );
}
