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
    fn select_seria(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let _ = self.exchange(8, &[]);
        let frames = self.exchange(4, &slot.to_le_bytes());
        let reply = frames.iter().find(|f| f[0] == 1 && op(f) == 4);
        assert!(
            reply.is_some_and(|f| f[16] == 1),
            "selection slot {slot}, reply {:?}",
            reply.map(|f| &f[16..])
        );
        let _ = self.exchange(1715, &[0; 16]);
        frames
    }
    fn select_town(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let frames = self.select_seria(slot);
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
    let password = std::env::var("GUILD_FACILITY_TEST_GAME_PASSWORD")
        .unwrap_or_else(|_| "social-test-only".into());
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
    source_guild_create_fixture(false);
}

#[test]
#[ignore = "current fd72 source exact own guild create/donate/first contract, isolated native TCP and MySQL"]
fn source_guild_create_then_donate_and_contract() {
    source_guild_create_fixture(true);
}

#[test]
#[ignore = "current fd72 source actual own guild crystal work start/cancel; isolated native TCP/SQL"]
fn source_guild_create_then_crystal_work() {
    source_guild_create_fixture(true);
}

#[test]
#[ignore = "actual fd72 source and native solo first founder hall visit and ordinary return"]
fn source_guild_create_then_hall_visit() {
    assert_eq!(std::env::var("GUILD_HALL_SOURCE_MODE").unwrap(), "1");
    source_guild_create_fixture(true);
}

fn source_guild_create_fixture(facility: bool) {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_CREATE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    if facility {
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert!(
            std::env::var("GUILD_FACILITY_TEST_GAME_PASSWORD")
                .is_ok_and(|p| p.len() == 48 && p.bytes().all(|b| b.is_ascii_hexdigit()))
        );
    }
    let (database_env, prefix) = if facility {
        (
            "RUST_GUILD_FACILITY_HOST_DATABASE",
            "dnf100_guild_facility_host_rust_",
        )
    } else {
        (
            "RUST_GUILD_CREATE_TEST_DATABASE",
            "dnf100_guild_create_rust_",
        )
    };
    let database = std::env::var(database_env).unwrap();
    assert!(
        database
            .strip_prefix(prefix)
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
    if facility {
        eprintln!("GUILD_FACILITY_HOST_STAGE:actual-founders");
        actual_first_contract_pair(&source, &store, &mut sql, &mut owner, &mut peer, &clock);
        if std::env::var("GUILD_HALL_SOURCE_MODE").as_deref() == Ok("1") {
            actual_first_hall_trip(&source, &store, &mut sql, &mut owner, &mut peer, &clock);
        }
    }
    let _ = peer.exchange(7, &[]);
    let selected = peer.select_town(0);
    assert!(selected.iter().any(|f| f[0] == 0 && op(f) == 58));
    assert_eq!(
        store.world_globals().unwrap()["Guilds"]["Groups"]["2"]["Name"],
        name
    );
    println!("GUILD_CREATE_NATIVE_PASS cases=13 intent=true expiry=true cancel=true durable=true");
}

/// Compare only the connection-local receipt identity through its real key.
/// All other durable guild fields, receipt input/message/value, wallet and
/// revision remain exact original source comparisons.
fn actual_first_contract_pair(
    source: &Value,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    owner: &mut Client,
    peer: &mut Client,
    clock: &Clock,
) {
    let cases = source["FacilityCases"].as_array().unwrap();
    let crystal = std::env::var("GUILD_CRYSTAL_SOURCE_MODE").as_deref() == Ok("1");
    assert_eq!(cases.len(), if crystal { 19 } else { 9 });
    let mut receipt_sequence = std::collections::BTreeMap::<String, u16>::new();
    let mut native_receipt = std::collections::BTreeMap::<String, String>::new();
    let owner_row = store.characters("guild_owner").unwrap()[0].clone();
    // Only the exact ordinary action2 fixture is admitted, not any other
    // facility or upgrade route. Invalid shapes cannot change the world.
    eprintln!("GUILD_FACILITY_HOST_STAGE:malformed-guard");
    let revision = store.world_revision().unwrap();
    let old = store.world_globals().unwrap();
    let mut unsupported = decode(&cases[0]["Body"]);
    unsupported[13..17].copy_from_slice(&1u32.to_le_bytes());
    for request in [&[][..], &unsupported[..]] {
        let frames = owner.exchange(1762, request);
        ack(&frames, 1762, &[0, 34, 0]);
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.world_globals().unwrap(), old);
    }
    for case in cases {
        let marker = match case["Label"].as_str().unwrap() {
            "unfunded" => "unfunded",
            "invalid donation" => "invalid-donation",
            "donation rollback" => "donation-rollback",
            "actual donation" => "actual-donation",
            "other guild unfunded" => "other-guild",
            "contract rollback" => "contract-rollback",
            "actual contract" => "actual-contract",
            "contract replay" => "contract-replay",
            "contract changed replay" => "changed-replay",
            "crystal cancel missing" => "crystal-cancel-missing",
            "crystal start rollback" => "crystal-start-rollback",
            "crystal starts" => "crystal-starts",
            "crystal start repeat" => "crystal-start-repeat",
            "crystal start replay" => "crystal-start-replay",
            "crystal start changed replay" => "crystal-start-changed",
            "crystal cancel rollback" => "crystal-cancel-rollback",
            "crystal cancels" => "crystal-cancels",
            "crystal cancel replay" => "crystal-cancel-replay",
            "crystal cancel repeat" => "crystal-cancel-repeat",
            _ => panic!("unknown source contract case"),
        };
        eprintln!("GUILD_FACILITY_HOST_STAGE:{marker}");
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        let account = case["Account"].as_str().unwrap();
        let client = if account == "guild_owner" {
            &mut *owner
        } else {
            assert_eq!(account, "guild_peer");
            &mut *peer
        };
        let before = store.world_revision().unwrap();
        let before_world = store.world_globals().unwrap();
        let before_roles: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER guild_facility_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild facility rollback'").unwrap();
        }
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let bytes = if opcode == 17 {
            chat(&format!("公会捐款 {}", case["Amount"].as_i64().unwrap()))
        } else {
            decode(&case["Body"])
        };
        let sequence = client.outbound;
        let receipt = case["Receipt"].as_str().unwrap_or("");
        let replay = case["Replay"] == true || case["Changed"] == true;
        if opcode == 1762 && case["Success"] == true && !replay {
            receipt_sequence.insert(receipt.to_string(), sequence);
        }
        if replay {
            client.outbound = receipt_sequence[receipt];
        }
        let frames = client.exchange(opcode, &bytes);
        if replay {
            client.outbound = sequence;
        }
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER guild_facility_fault").unwrap();
        }
        if opcode == 1762 {
            ack(&frames, 1762, &decode(&case["Ack"]));
        } else {
            assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 17));
        }
        if !case["MessageBytes"].is_null() {
            feedback(&frames, case);
        } else {
            assert!(!frames.iter().any(|f| f[0] == 0 && op(f) == 488));
        }
        let expected_packets = case["Packets"].as_array().unwrap();
        let shown: Vec<_> = frames
            .iter()
            .filter(|f| {
                f[0] == 0
                    && matches!(
                        op(f),
                        14 | 127 | 70 | 283 | 1819 | 1821 | 1822 | 1912 | 1914
                    )
            })
            .collect();
        assert_eq!(shown.len(), expected_packets.len());
        for (frame, want) in shown.iter().zip(expected_packets) {
            assert_eq!(u64::from(op(frame)), want["Opcode"].as_u64().unwrap());
            assert_eq!(&frame[16..], decode(&want["Body"]));
        }
        if opcode == 1762 && case["Success"] == true {
            let scene = frames
                .iter()
                .find(|f| f[0] == 0 && op(f) == 2)
                .expect("actual current guild actor summary");
            let scene = &scene[16..];
            let template = include_bytes!("../resources/native-entry/TownUserInfo637.bin");
            let old = u32::from_le_bytes(template[147..151].try_into().unwrap()) as isize;
            let new = u32::from_le_bytes(scene[147..151].try_into().unwrap()) as isize;
            let offset = (536isize + new - old) as usize;
            assert_eq!(
                u32::from_le_bytes(scene[offset..offset + 4].try_into().unwrap()),
                case["GuildId"].as_u64().unwrap() as u32
            );
            assert_eq!(
                u32::from_le_bytes(scene[offset + 4..offset + 8].try_into().unwrap()),
                0
            );
            let applications = frames.iter().find(|f| f[0] == 1 && op(f) == 352).unwrap();
            assert_eq!(&applications[16..], decode(&case["Applications"]));
        }
        assert_eq!(
            store.characters(account).unwrap()[0].state().unwrap()["gold"],
            case["Gold"]
        );
        let expected_world: Value =
            serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
        let actual_world = store.world_globals().unwrap();
        let mut unrelated_before = before_world.clone();
        let mut unrelated_after = actual_world.clone();
        unrelated_before.as_object_mut().unwrap().remove("Guilds");
        unrelated_after.as_object_mut().unwrap().remove("Guilds");
        assert_eq!(unrelated_before, unrelated_after);
        let after_roles: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        assert_eq!(before_roles.len(), after_roles.len());
        for (prior, next) in before_roles.iter().zip(&after_roles) {
            let mut prior: CharacterRecord = serde_json::from_str(prior).unwrap();
            let mut next: CharacterRecord = serde_json::from_str(next).unwrap();
            if prior.account_id == account && opcode == 17 && case["Success"] == true {
                let mut a = prior.state().unwrap();
                let mut b = next.state().unwrap();
                a.as_object_mut().unwrap().remove("gold");
                b.as_object_mut().unwrap().remove("gold");
                assert_eq!(a, b);
                prior.state_json.clear();
                next.state_json.clear();
            }
            assert_eq!(prior, next);
        }
        let mut expected = expected_world["Guilds"].clone();
        let actual = &actual_world["Guilds"];
        let expected_receipts = expected["Groups"]["1"]["Extension"]["Receipts"]
            .as_object_mut()
            .unwrap();
        let actual_receipts = actual["Groups"]["1"]["Extension"]["Receipts"]
            .as_object()
            .unwrap();
        assert_eq!(expected_receipts.len(), actual_receipts.len());
        let source_receipts = std::mem::take(expected_receipts);
        for (source_key, value) in source_receipts {
            let seq = receipt_sequence[&source_key];
            let (key, observed) = actual_receipts
                .iter()
                .find(|(key, _)| {
                    let parts: Vec<_> = key.split(':').collect();
                    parts.len() == 5 && parts[3] == seq.to_string() && parts[4] == "1762"
                })
                .expect("committed source receipt identity");
            let parts: Vec<_> = key.split(':').collect();
            assert_eq!(parts[0], owner_row.id.to_string());
            assert_eq!(parts[1].len(), 32);
            assert!(parts[1].bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(parts[2].parse::<u64>().is_ok());
            assert_eq!(*observed, value);
            if let Some(previous) = native_receipt.insert(source_key, key.clone()) {
                assert_eq!(*key, previous);
            }
            expected_receipts.insert(key.clone(), value);
        }
        assert_eq!(*actual, expected);
        assert_eq!(
            store.world_revision().unwrap() - before,
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap()
        );
        // The second guild must not receive the first guild's live refresh.
        let other = if account == "guild_owner" {
            peer.probe()
        } else {
            owner.probe()
        };
        assert!(
            !other
                .iter()
                .any(|f| f[0] == 0 && matches!(op(f), 127 | 70 | 1819 | 1821 | 1822))
        );
    }
    let _ = owner.exchange(7, &[]);
    let selected = owner.select_town(0);
    assert!(selected.iter().any(|f| f[0] == 0 && op(f) == 58));
    assert_eq!(
        store.characters("guild_owner").unwrap()[0].state().unwrap()["gold"],
        140000
    );
    assert_eq!(
        store.world_globals().unwrap()["Guilds"]["Groups"]["1"]["Funds"],
        if crystal { 47000 } else { 57000 }
    );
    if crystal {
        let world = store.world_globals().unwrap();
        let group = &world["Guilds"]["Groups"]["1"];
        assert_eq!(group["Crystals"], 0);
        assert_eq!(group["Extension"]["Benefits"], serde_json::json!([]));
    }
    eprintln!("GUILD_FACILITY_HOST_STAGE:complete");
}

fn actual_first_hall_trip(
    source: &Value,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    owner: &mut Client,
    peer: &mut Client,
    clock: &Clock,
) {
    fn physical(sql: &mut Conn) -> Value {
        let accounts: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap();
        let characters: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        let world: (i64, String) = sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        let documents: Vec<(String, i64, String)> = sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        serde_json::json!({"accounts":accounts,"characters":characters,"world":world,"documents":documents})
    }
    let hall = &source["Hall"];
    assert_eq!(hall["Complete"], true);
    assert_eq!(hall["Scope"], "source-only-current-own-guild-hall");
    assert_eq!(hall["NoPromotion"], true);
    assert_eq!(hall["NoWrite"], true);
    assert_eq!(hall["Before"], hall["After"]);
    let visits = hall["Visits"].as_array().unwrap();
    assert_eq!(visits.len(), 2);
    assert_eq!(visits[0]["Label"], "hall");
    assert_eq!(visits[1]["Label"], "return");
    let hall_move = decode(&visits[0]["Move"]);
    let hall_precheck = decode(&visits[0]["Precheck"]);
    assert_eq!(hall_move, [8, 0, 0, 0, 0, 244, 1, 200, 0, 5]);
    assert_eq!(
        decode(&visits[1]["Move"]),
        [38, 0, 0, 0, 0, 110, 2, 196, 0, 5]
    );
    // Both existing real independently founded current owners make their
    // actual ordinary C1418 exit. Only first owner has the genuine original
    // first contract; peer's own guild is unfunded and never becomes admitted.
    for client in [&mut *peer, &mut *owner] {
        ack(&client.exchange(7, &[]), 7, &[1, 0, 0, 0, 0]);
        let _ = client.select_seria(0);
        let exit = client.exchange(1418, &[]);
        assert!(
            exit.iter()
                .any(|f| f[0] == 1 && op(f) == 1418 && f[16] == 1)
        );
        let area = exit.iter().find(|f| f[0] == 0 && op(f) == 23).unwrap();
        assert_eq!(&area[18..28], &decode(&visits[1]["Move"]));
    }
    let _ = owner.probe();
    let _ = peer.probe();
    let before = physical(sql);
    let globals = store.world_globals().unwrap();
    assert_eq!(globals["Guilds"]["Groups"]["1"]["Funds"], 57000);
    assert_eq!(globals["Guilds"]["Groups"]["1"]["Promotion"], 0);
    assert_eq!(globals["Guilds"]["Groups"]["2"]["Funds"], 0);
    eprintln!("GUILD_HALL_NATIVE_STAGE:unqualified-owner");
    ack(&peer.exchange(745, &hall_precheck), 745, &[0, 19, 0]);
    let denied = peer.exchange(36, &hall_move);
    let mut denied_body = vec![0, 20, 0];
    denied_body.extend(&hall_move[..5]);
    ack(&denied, 36, &denied_body);
    assert!(!denied.iter().any(|f| f[0] == 0 && op(f) == 23));
    assert_eq!(physical(sql), before);
    eprintln!("GUILD_HALL_NATIVE_STAGE:no-precheck");
    ack(&owner.exchange(36, &hall_move), 36, &denied_body);
    assert_eq!(physical(sql), before);
    eprintln!("GUILD_HALL_NATIVE_STAGE:expired-precheck");
    ack(&owner.exchange(745, &hall_precheck), 745, &[1]);
    // Advance only the already existing injected monotonic test clock. No
    // wall-clock, account, guild or position qualification is fabricated.
    clock.1.fetch_add(2001, Ordering::SeqCst);
    ack(&owner.exchange(36, &hall_move), 36, &denied_body);
    assert_eq!(physical(sql), before);
    // Re-establish a real new ordinary selection and C1418 door witness.
    ack(&owner.exchange(7, &[]), 7, &[1, 0, 0, 0, 0]);
    let _ = owner.select_seria(0);
    let exit = owner.exchange(1418, &[]);
    assert!(
        exit.iter()
            .any(|f| f[0] == 1 && op(f) == 1418 && f[16] == 1)
    );
    let area = exit.iter().find(|f| f[0] == 0 && op(f) == 23).unwrap();
    assert_eq!(&area[18..28], &decode(&visits[1]["Move"]));
    let _ = owner.probe();
    let _ = peer.probe();
    let before = physical(sql);
    let owner_id = store.characters("guild_owner").unwrap()[0].id;
    for case in visits {
        let label = case["Label"].as_str().unwrap();
        eprintln!(
            "GUILD_HALL_NATIVE_STAGE:{}",
            if label == "hall" { "hall" } else { "return" }
        );
        let precheck = owner.exchange(745, &decode(&case["Precheck"]));
        let expected_pre = decode(&case["Reply"][0]);
        assert_eq!(precheck.len(), 1);
        assert_eq!((precheck[0][0], op(&precheck[0])), (1, 745));
        assert_eq!(&precheck[0][16..], &expected_pre[16..]);
        assert_eq!(physical(sql), before);
        let moved = owner.exchange(36, &decode(&case["Move"]));
        let self_area: Vec<_> = moved
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 23 | 24))
            .collect();
        assert!(self_area.len() >= 2);
        assert_eq!((op(self_area[0]), op(self_area[1])), (23, 24));
        for (actual, wanted) in self_area.iter().zip(case["Frames"].as_array().unwrap()) {
            let expected = decode(wanted);
            assert_eq!((actual[0], op(actual)), (expected[0], op(&expected)));
            assert_eq!(&actual[16..], &expected[16..]);
        }
        assert!(!moved.iter().any(|f| f[0] == 1 && op(f) == 36));
        let other = peer.probe();
        // Source same public street may remove/reannounce when owner moves,
        // but no foreign guild hall peer or its scene is ever published.
        assert!(!other.iter().any(|f| f[0] == 0 && op(f) == 23));
        for f in other.iter().filter(|f| f[0] == 0 && op(f) == 24) {
            assert_eq!(&f[16..20], &38u32.to_le_bytes());
            assert_eq!(f[20], 0);
        }
        if label == "hall" {
            assert!(!other.iter().any(|f| f[0] == 0 && op(f) == 2));
            for f in self_area.iter().skip(1) {
                // Hall actor list is exactly the current owner; legitimate
                // visibility refreshes never add the other guild's actor.
                assert_eq!(op(f), 24);
                assert_eq!(&f[16..20], &8u32.to_le_bytes());
                assert_eq!(f[20], 0);
                assert_eq!(u16::from_le_bytes(f[21..23].try_into().unwrap()), 1);
                assert_eq!(u16::from_le_bytes(f[23..25].try_into().unwrap()), owner_id);
            }
        }
        assert_eq!(physical(sql), before);
    }
    eprintln!("GUILD_HALL_NATIVE_STAGE:complete");
    println!(
        "NATIVE_GUILD_HALL_PASS actual-owner=true C1418=true precheck=2 C36=2 hall=8/0 safe-return=true no-promotion=true no-write=true other-guild-denied=true"
    );
}
