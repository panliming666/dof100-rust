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
    fn select_town(&mut self, slot: u16, public: bool) -> Vec<Vec<u8>> {
        let _ = self.exchange(8, &[]);
        let frames = self.exchange(4, &slot.to_le_bytes());
        let reply = frames.iter().find(|f| f[0] == 1 && op(f) == 4);
        assert!(
            reply.is_some_and(|f| f[16] == 1),
            "selection slot {slot}, reply {:?}",
            reply.map(|f| &f[16..])
        );
        let _ = self.exchange(1715, &[0; 16]);
        if public {
            let mut area = [0; 20];
            area[..4].copy_from_slice(&38u32.to_le_bytes());
            area[4] = 0;
            area[5..7].copy_from_slice(&622u16.to_le_bytes());
            area[7..9].copy_from_slice(&196u16.to_le_bytes());
            area[9] = 5;
            let _ = self.exchange(36, &area);
        }
        frames
    }
}
fn open(
    auth: &AuthService<NativeMysqlStore>,
    address: SocketAddr,
    account: &str,
    mac: &str,
    now: u64,
    public: bool,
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
    let selected = c.select_town(0, public);
    (c, selected)
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

fn notices(frames: &[Vec<u8>], reserved: bool) -> Vec<(u16, Vec<u8>)> {
    frames
        .iter()
        .filter(|frame| frame[0] == 0 && (op(frame) == 12 || !reserved && op(frame) == 488))
        .map(|frame| (op(frame), frame[16..].to_vec()))
        .collect()
}
fn compare(frames: &[Vec<u8>], case: &Value, account: &str) {
    let reserved = case["Reserved"].as_bool().unwrap();
    let expected = case["Expected"][account]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["Opcode"].as_u64().unwrap() as u16, decode(&row["Body"])))
        .collect::<Vec<_>>();
    assert_eq!(
        notices(frames, reserved),
        expected,
        "{} receiver {account}",
        case["Label"]
    );
}

fn invite(source: &mut Client, target: &mut Client, source_id: u16, target_id: u16) {
    let mut body = target_id.to_le_bytes().to_vec();
    body.extend([0; 11]);
    ack(&source.exchange(10, &body), 10, &[1]);
    assert!(
        target
            .probe()
            .iter()
            .any(|f| f[0] == 0 && op(f) == 7 && f[16..18] == source_id.to_le_bytes())
    );
    let mut decision = source_id.to_le_bytes().to_vec();
    decision.push(0);
    decision.extend(0u32.to_le_bytes());
    let expected = [vec![1], source_id.to_le_bytes().to_vec(), vec![0]].concat();
    ack(&target.exchange(11, &decision), 11, &expected);
}
fn ack(frames: &[Vec<u8>], opcode: u16, expected: &[u8]) {
    let frame = frames
        .iter()
        .rfind(|f| f[0] == 1 && op(f) == opcode)
        .unwrap();
    assert_eq!(&frame[16..], expected);
}
#[test]
#[ignore = "pinned C# ordinary party chat and current membership; isolated native TCP/MySQL"]
fn source_party_chat_membership_privacy_and_rate() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_PARTY_CHAT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_PARTY_CHAT_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_party_chat_rust_")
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

    let actor_ids = initial["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| {
            let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
            (row.account_id, row.id)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut clients = std::collections::BTreeMap::new();
    for (index, account) in [
        "chat_origin",
        "chat_near",
        "chat_block",
        "chat_room",
        "chat_muted",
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
            true,
        );
        clients.insert(account, client);
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    for case in cases {
        let account = case["Account"].as_str().unwrap();
        match case["Transition"].as_str().unwrap() {
            "join" => {
                let mut a = clients.remove("chat_origin").unwrap();
                let mut create = [0; 15];
                create[1] = 1;
                create[2] = 4;
                ack(&a.exchange(12, &create), 12, &[1]);
                for member in ["chat_near", "chat_block", "chat_room"] {
                    invite(
                        &mut a,
                        clients.get_mut(member).unwrap(),
                        actor_ids["chat_origin"],
                        actor_ids[member],
                    );
                }
                clients.insert("chat_origin", a);
            }
            "room-private" => {
                let _ = clients
                    .get_mut("chat_room")
                    .unwrap()
                    .exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
            }
            "room-leave" => {
                ack(
                    &clients.get_mut("chat_room").unwrap().exchange(13, &[0; 4]),
                    13,
                    &[1],
                );
            }
            "leader-leave" => {
                ack(
                    &clients
                        .get_mut("chat_origin")
                        .unwrap()
                        .exchange(13, &u32::from(actor_ids["chat_near"]).to_le_bytes()),
                    13,
                    &[1],
                );
            }
            "block-reentry" => {
                let mut old = clients.remove("chat_block").unwrap();
                let _ = old.exchange(7, &[]);
                drop(old);
                let (client, _) = open(&auth, address, "chat_block", "aabbccddee12", now, true);
                clients.insert("chat_block", client);
            }
            "roster" => {
                let _ = clients.get_mut(account).unwrap().exchange(7, &[]);
            }
            _ => {}
        }
        for client in clients.values_mut() {
            let _ = client.probe();
        }
        if !case["Rate"].as_bool().unwrap() {
            clock.1.fetch_add(1000, Ordering::SeqCst);
        }
        let before = store.world_revision().unwrap();
        let globals = store.world_globals().unwrap();
        let (_, roster) = store.account_snapshot_with_all_characters(account).unwrap();
        let frames = clients
            .get_mut(account)
            .unwrap()
            .exchange(17, &decode(&case["Body"]));
        compare(&frames, case, account);
        for (&name, client) in &mut clients {
            if name != account {
                compare(&client.probe(), case, name);
            }
        }
        assert_eq!(store.world_revision().unwrap(), before, "{}", case["Label"]);
        assert!(
            store.world_globals().unwrap() == globals,
            "party chat modified globals"
        );
        let (_, after) = store.account_snapshot_with_all_characters(account).unwrap();
        assert!(after == roster, "party chat modified roles");
    }
    println!("PARTY_CHAT_NATIVE_PASS cases=17 authority=true privacy=true rate=true");
}
