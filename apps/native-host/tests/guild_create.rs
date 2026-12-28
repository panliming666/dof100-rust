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
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap();
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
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
    let login =
        serde_json::to_vec(&json!({"account":account,"password":"social-test-only","mac":mac}))
            .unwrap();
    assert_eq!(auth.login(&login, now).unwrap().status, 200);
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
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
fn chat(text: &str) -> Vec<u8> {
    let mut body = vec![2, 0, 0, 0, 0, 0, 0];
    body.extend(encoded(text));
    body
}
fn ack(frames: &[Vec<u8>], opcode: u16, body: &[u8]) {
    assert_eq!(
        &frames
            .iter()
            .find(|f| f[0] == 1 && op(f) == opcode)
            .expect("command ack")[16..],
        body
    );
}
fn feedback(frames: &[Vec<u8>], case: &Value) {
    let raw = decode(&case["MessageBytes"]);
    let mut detail = vec![2];
    detail.extend((raw.len() as u32).to_le_bytes());
    detail.extend(raw);
    let mut short = detail.clone();
    short[0] = 3;
    let notices = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .map(|f| f[16..].to_vec())
        .collect::<Vec<_>>();
    assert_eq!(notices, vec![detail, short], "{}", case["Label"]);
}
fn check_case(client: &mut Client, store: &NativeMysqlStore, case: &Value) {
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let frames = client.exchange(156, &encoded(case["Name"].as_str().unwrap()));
    let success = case["Success"].as_bool().unwrap();
    ack(&frames, 156, if success { &[1] } else { &[0, 106, 0] });
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 0 && op(f) == 673 && f[16..] == [u8::from(success)])
    );
    if !success {
        feedback(&frames, case);
    }
    assert_eq!(store.world_revision().unwrap(), before);
    assert_eq!(store.world_globals().unwrap(), globals);
}
fn create_case(
    client: &mut Client,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    via_chat: bool,
) {
    let before = store.world_revision().unwrap();
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("CREATE TRIGGER guild_create_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild creation fault'").unwrap();
    }
    let frames = if via_chat {
        client.exchange(
            17,
            &chat(&format!("确认建会 {}", case["Name"].as_str().unwrap())),
        )
    } else {
        client.exchange(68, &1i32.to_le_bytes())
    };
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("DROP TRIGGER guild_create_fault").unwrap();
    }
    let success = case["Success"].as_bool().unwrap();
    if via_chat {
        assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 17));
    } else {
        ack(&frames, 68, if success { &[1] } else { &[0, 106, 0] });
    }
    feedback(&frames, case);
    let expected = case["Packets"].as_array().unwrap();
    let actual = frames
        .iter()
        .filter(|f| {
            f[0] == 0
                && matches!(
                    op(f),
                    14 | 71 | 127 | 70 | 283 | 1819 | 1821 | 1822 | 1912 | 1914
                )
        })
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), expected.len(), "{}", case["Label"]);
    for (frame, packet) in actual.iter().zip(expected) {
        assert_eq!(u64::from(op(frame)), packet["Opcode"].as_u64().unwrap());
        assert_eq!(
            &frame[16..],
            decode(&packet["Body"]),
            "{} N{}",
            case["Label"],
            op(frame)
        );
    }
    let account = case["Account"].as_str().unwrap();
    let actual = store.characters(account).unwrap()[0].state().unwrap();
    assert_eq!(actual["gold"], case["Gold"], "{}", case["Label"]);
    let expected_globals: Value =
        serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(
        store.world_globals().unwrap()["Guilds"],
        expected_globals["Guilds"],
        "{}",
        case["Label"]
    );
    assert_eq!(
        store.world_revision().unwrap() - before,
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap()
    );
}
#[test]
#[ignore = "pinned C# guild creation plus isolated native TCP/MySQL; GitHub Actions only"]
fn source_guild_creation_intents_and_durable_fee() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_CREATE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_CREATE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_create_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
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
            .user(Some("cn100_audit"))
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

    let (mut owner, _) = open(&auth, address, "guild_owner", "aabbccddee10", now);
    let (mut peer, _) = open(&auth, address, "guild_peer", "aabbccddee11", now);
    let (mut low, _) = open(&auth, address, "guild_low", "aabbccddee12", now);
    let (mut short, _) = open(&auth, address, "guild_short", "aabbccddee13", now);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    ack(&owner.exchange(156, &encoded("TempGuild")), 156, &[1]);
    let bad_name = [vec![0], encoded("OtherGuild")].concat();
    ack(&owner.exchange(733, &bad_name), 733, &[0, 106, 0]);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    ack(&owner.exchange(156, &encoded("TempGuild")), 156, &[1]);
    ack(&owner.exchange(158, &[1]), 158, &[0, 106, 0]);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    ack(&owner.exchange(156, &encoded("TempGuild")), 156, &[1]);
    ack(&owner.exchange(735, &[]), 735, &[1]);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    ack(&owner.exchange(156, &encoded("TempGuild")), 156, &[1]);
    clock.1.fetch_add(61_000, Ordering::SeqCst);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    ack(&owner.exchange(156, &encoded("TempGuild")), 156, &[1]);
    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(0);
    ack(&owner.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    assert!(store.world_globals().unwrap()["Guilds"].is_null());
    for case in &cases[..3] {
        check_case(&mut owner, &store, case);
    }
    check_case(&mut low, &store, &cases[3]);
    check_case(&mut short, &store, &cases[4]);
    check_case(&mut owner, &store, &cases[5]);
    check_case(&mut peer, &store, &cases[6]);
    let name = [vec![0], encoded(cases[5]["Name"].as_str().unwrap())].concat();
    ack(&owner.exchange(733, &name), 733, &[1]);
    create_case(&mut owner, &store, &mut sql, &cases[7], false);
    create_case(&mut peer, &store, &mut sql, &cases[8], false);
    check_case(&mut owner, &store, &cases[9]);
    check_case(&mut peer, &store, &cases[10]);
    create_case(&mut peer, &store, &mut sql, &cases[11], false);
    ack(&peer.exchange(68, &1i32.to_le_bytes()), 68, &[0, 106, 0]);
    let base = store.world_revision().unwrap();
    let _ = peer.exchange(17, &chat("创建公会 TempGuild"));
    let _ = peer.exchange(17, &chat("取消建会"));
    let _ = peer.exchange(17, &chat("确认建会 TempGuild"));
    assert_eq!(store.world_revision().unwrap(), base);
    let name = cases[12]["Name"].as_str().unwrap();
    let prompt = peer.exchange(17, &chat(&format!("创建公会 {name}")));
    assert!(prompt.iter().any(|f| f[0] == 0 && op(f) == 488));
    create_case(&mut peer, &store, &mut sql, &cases[12], true);
    let _ = peer.exchange(7, &[]);
    let selected = peer.select_town(0);
    assert!(selected.iter().any(|f| f[0] == 0 && op(f) == 58));
    assert_eq!(
        store.world_globals().unwrap()["Guilds"]["Groups"]["2"]["Name"],
        name
    );
    println!("GUILD_CREATE_NATIVE_PASS cases=13 intent=true expiry=true cancel=true durable=true");
}
