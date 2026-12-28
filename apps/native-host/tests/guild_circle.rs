use base64::{Engine, engine::general_purpose::STANDARD};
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

fn safe_book(mut guilds: Value) -> Value {
    for group in guilds["Groups"].as_object_mut().unwrap().values_mut() {
        let extension = &mut group["Extension"];
        for circle in extension["Circles"].as_object_mut().unwrap().values_mut() {
            circle["Password"] = json!(!circle["Password"].as_str().unwrap().is_empty());
        }
        let mut receipts = extension["Receipts"]
            .as_object()
            .unwrap()
            .values()
            .map(|receipt| json!({"Message":receipt["Message"],"Value":receipt["Value"]}))
            .collect::<Vec<_>>();
        receipts.sort_by_key(Value::to_string);
        extension["Receipts"] = json!(receipts);
    }
    guilds
}
fn physical(store: &NativeMysqlStore, before: i64, globals: &Value, case: &Value) {
    let expected: Value = serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    let mut actual = store.world_globals().unwrap();
    assert!(
        safe_book(actual["Guilds"].clone()) == safe_book(expected["Guilds"].clone()),
        "{} semantic guild ledger",
        case["Label"]
    );
    actual.as_object_mut().unwrap().remove("Guilds");
    assert!(
        actual == *globals,
        "circle action modified unrelated globals"
    );
    assert_eq!(
        store.world_revision().unwrap() - before,
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap(),
        "{}",
        case["Label"]
    );
}
fn visible(frames: &[Vec<u8>], view: &Value, list_only: bool) {
    assert_eq!(body(frames, 0, 1912).unwrap(), decode(&view["Circles"]));
    assert_eq!(body(frames, 0, 1914).unwrap(), decode(&view["Members"]));
    if list_only {
        assert!(body(frames, 0, 70).is_none() && body(frames, 0, 127).is_none());
        return;
    }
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
        u32::from_le_bytes(scene[offset + 4..offset + 8].try_into().unwrap()),
        view["Circle"].as_u64().unwrap() as u32
    );
}
fn credential_protection(store: &NativeMysqlStore, codes: &[String], legacy_migrated: bool) {
    let globals = store.world_globals().unwrap();
    for group in globals["Guilds"]["Groups"].as_object().unwrap().values() {
        for circle in group["Extension"]["Circles"].as_object().unwrap().values() {
            let stored = circle["Password"].as_str().unwrap();
            if stored.is_empty() {
                continue;
            }
            if group["Id"] == 1 && circle["Id"] == 1 && !legacy_migrated {
                assert!(
                    stored == codes[0],
                    "legacy synthetic source value changed unexpectedly"
                );
            } else {
                assert!(
                    stored.starts_with("pbkdf2-sha256$")
                        && !codes.iter().any(|code| code == stored),
                    "new code is not protected"
                );
            }
        }
        for (key, receipt) in group["Extension"]["Receipts"].as_object().unwrap() {
            if key.ends_with(":1774") {
                assert!(
                    receipt["Input"].as_str().unwrap().starts_with("circle-v1$"),
                    "raw circle request persisted"
                );
            }
        }
    }
}
#[test]
#[ignore = "pinned C# normal guild circles and protected access; isolated native TCP/MySQL"]
fn source_guild_circle_lifecycle_and_protected_private_access() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_CIRCLE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_CIRCLE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_circle_rust_")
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

    let mut clients = std::collections::BTreeMap::new();
    for (index, account) in [
        "circle_owner",
        "circle_lead",
        "circle_member",
        "circle_peer",
        "circle_invite",
        "circle_rate",
        "circle_other",
        "circle_guest",
    ]
    .into_iter()
    .enumerate()
    {
        let (client, _) = open(
            &auth,
            address,
            account,
            &format!("aabbccddee{}", 10 + index),
            now,
        );
        clients.insert(account, client);
    }
    let codes = [
        "GUILD_FIXTURE_LEGACY_CODE",
        "GUILD_FIXTURE_FIRST_CODE",
        "GUILD_FIXTURE_CHANGED_CODE",
        "GUILD_FIXTURE_WRONG_CODE",
    ]
    .map(|k| std::env::var(k).unwrap());
    assert!(
        codes
            .iter()
            .all(|code| code.len() == 4 && code.bytes().all(|b| b.is_ascii_alphanumeric()))
    );
    let guest = clients
        .get_mut("circle_guest")
        .unwrap()
        .exchange(1774, &[0; 118]);
    ack(&guest, 1774, &[0, 34, 0]);
    let malformed = clients
        .get_mut("circle_owner")
        .unwrap()
        .exchange(1774, &[0; 117]);
    ack(&malformed, 1774, &[0, 34, 0]);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 46);
    let mut replay = None;
    let mut legacy_migrated = false;
    for case in cases {
        let account = case["Account"].as_str().unwrap();
        let transition = case["Transition"].as_str().unwrap();
        let request = decode(&case["Body"]);
        if transition == "rate-recovery" {
            let mut old = clients.remove(account).unwrap();
            let _ = old.exchange(7, &[]);
            drop(old);
            let (client, _) = open(&auth, address, account, "aabbccddee15", now);
            clients.insert(account, client);
            let before = store.world_revision().unwrap();
            let denied = clients.get_mut(account).unwrap().exchange(1774, &request);
            let action = case["Action"].as_u64().unwrap() as u32;
            let expected = [
                vec![1],
                action.to_le_bytes().to_vec(),
                1u32.to_le_bytes().to_vec(),
            ]
            .concat();
            ack(&denied, 1774, &expected);
            assert_eq!(
                store.world_revision().unwrap(),
                before,
                "limit bypassed on reentry"
            );
            clock.1.fetch_add(60_001, Ordering::SeqCst);
        }
        for client in clients.values_mut() {
            let _ = client.probe();
        }
        let before = store.world_revision().unwrap();
        let mut globals = store.world_globals().unwrap();
        globals.as_object_mut().unwrap().remove("Guilds");
        let (_, roster) = store.account_snapshot_with_all_characters(account).unwrap();
        let client = clients.get_mut(account).unwrap();
        let sequence = client.outbound;
        if case["Label"] == "matching private code" {
            replay = Some(sequence);
        }
        if transition == "replay" {
            client.outbound = replay.unwrap();
        }
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER guild_circle_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild circle fault'").unwrap();
        }
        let frames = client.exchange(1774, &request);
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER guild_circle_fault").unwrap();
        }
        if transition == "replay" {
            client.outbound = sequence;
        }
        ack(&frames, 1774, &decode(&case["Ack"]));
        feedback(&frames, case);
        if case["Label"] == "explicit legacy code change" {
            legacy_migrated = true;
        }
        physical(&store, before, &globals, case);
        credential_protection(&store, &codes, legacy_migrated);
        let (_, after) = store.account_snapshot_with_all_characters(account).unwrap();
        assert!(after == roster, "circle action changed roles");
        if case["Success"].as_bool().unwrap() {
            visible(&frames, &case["Views"][account], transition == "list");
        } else {
            assert!(body(&frames, 0, 127).is_none() && body(&frames, 0, 1912).is_none());
        }
        for (&name, peer) in &mut clients {
            if name == account {
                continue;
            }
            let frames = peer.probe();
            if case["Success"].as_bool().unwrap()
                && transition != "list"
                && !case["Views"][name].is_null()
            {
                visible(&frames, &case["Views"][name], false);
            } else {
                assert!(
                    body(&frames, 0, 127).is_none()
                        && body(&frames, 0, 70).is_none()
                        && body(&frames, 0, 1912).is_none()
                        && body(&frames, 0, 1914).is_none(),
                    "{} leaked to {name}",
                    case["Label"]
                );
            }
        }
    }
    let owner = clients.get_mut("circle_owner").unwrap();
    let _ = owner.exchange(7, &[]);
    let before = store.world_revision().unwrap();
    let rejected = owner.exchange(1774, &[0; 118]);
    ack(&rejected, 1774, &[0, 34, 0]);
    assert_eq!(store.world_revision().unwrap(), before);
    println!("GUILD_CIRCLE_NATIVE_PASS cases=46 authority=true privacy=true rate=true replay=true");
}
