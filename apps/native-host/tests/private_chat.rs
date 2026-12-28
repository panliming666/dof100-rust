use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    private_chat::{self, ADVENTURE_WHISPER, NAMED_NOTICE, ORDINARY_NOTICE},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};
fn bytes(text: &str) -> Vec<u8> {
    let body = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(text)
        .unwrap();
    let mut out = (body.len() as u32).to_le_bytes().to_vec();
    out.extend(body);
    out
}
#[test]
fn named_decoder_and_monotonic_gate_do_not_admit_malformed_or_public_requests() {
    let mut body = vec![70, 0, 0, 0, 0, 0, 0];
    body.extend(bytes("hello"));
    body.extend(bytes("Owner Group"));
    body.extend([99, 0]);
    let decoded = private_chat::request(&body).unwrap().unwrap();
    assert_eq!(decoded.mode, ADVENTURE_WHISPER);
    assert_eq!(decoded.target, "Owner Group");
    let mut malformed = body.clone();
    malformed.push(1);
    assert!(private_chat::request(&malformed).unwrap().is_none());
    body[0] = 0;
    assert!(!private_chat::is_named(&body));
    assert!(private_chat::request(&body).unwrap().is_none());
    let mut last = None;
    assert!(private_chat::rate_allowed(&mut last, 1000));
    assert!(!private_chat::rate_allowed(&mut last, 1249));
    assert!(!private_chat::rate_allowed(&mut last, 900));
    assert!(private_chat::rate_allowed(&mut last, 1250));
}
struct Clock {
    unix: AtomicU64,
    mono: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.unix.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.mono.load(Ordering::SeqCst))
    }
}
impl Clock {
    fn add(&self, delta: i64) {
        self.mono.fetch_add(delta, Ordering::SeqCst);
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
    fn select_town(&mut self, slot: u16) {
        let frames = self.exchange(4, &slot.to_le_bytes());
        assert!(
            frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1),
            "current player selection"
        );
        let _ = self.exchange(1715, &[0; 16]);
        let mut area = [0; 20];
        area[..4].copy_from_slice(&38u32.to_le_bytes());
        area[4] = 0;
        area[5..7].copy_from_slice(&622u16.to_le_bytes());
        area[7..9].copy_from_slice(&196u16.to_le_bytes());
        area[9] = 5;
        let _ = self.exchange(36, &area);
    }
}
fn open(
    auth: &AuthService<NativeMysqlStore>,
    address: SocketAddr,
    account: &str,
    mac: &str,
    now: u64,
) -> Client {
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
    c.select_town(0);
    c
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn named_frames(frames: &[Vec<u8>]) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), NAMED_NOTICE | ORDINARY_NOTICE))
        .collect()
}
fn verify_delivery(sender: &mut Client, recipient: &mut Client, case: &Value, expected: bool) {
    let origin = sender.exchange(17, &decode(&case["Body"]));
    let destination = recipient.probe();
    let origins = named_frames(&origin);
    let destinations = named_frames(&destination);
    assert_eq!(origins.len(), 1, "sender result {}", case["Label"]);
    if expected {
        assert_eq!(destinations.len(), 1, "recipient {}", case["Label"]);
        assert_eq!(op(destinations[0]), NAMED_NOTICE);
        assert_eq!(&destinations[0][16..], decode(&case["Incoming"]));
        assert_eq!(op(origins[0]), case["EchoOpcode"].as_u64().unwrap() as u16);
        assert_eq!(&origins[0][16..], decode(&case["Echo"]));
    } else {
        assert!(
            destinations.is_empty(),
            "undeliverable named message leaked"
        );
        assert_eq!(op(origins[0]), NAMED_NOTICE);
        assert_eq!(&origins[0][16..], decode(&case["Unavailable"]));
    }
}
#[test]
#[ignore = "pinned C# named chat and isolated two-peer native TCP/MySQL; GitHub Actions only"]
fn source_named_chat_recipient_privacy_rate_and_generation() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_NAMED_CHAT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_CHAT_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_chat_rust_")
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
    let clock = Arc::new(Clock {
        unix: AtomicU64::new(now),
        mono: AtomicI64::new(10000),
    });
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
    let mut recipient = open(&auth, address, "privacy_owner", "aabbccddee10", now);
    let mut sender = open(&auth, address, "privacy_peer", "aabbccddee11", now);
    let mut ambiguous1 = open(&auth, address, "privacy_ambig1", "aabbccddee12", now);
    let mut ambiguous2 = open(&auth, address, "privacy_ambig2", "aabbccddee13", now);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for (index, case) in cases.iter().enumerate() {
        clock.add(300);
        verify_delivery(
            &mut sender,
            &mut recipient,
            case,
            case["Deliver"].as_bool().unwrap(),
        );
        assert!(named_frames(&ambiguous1.probe()).is_empty());
        assert!(named_frames(&ambiguous2.probe()).is_empty());
        if index == 0 {
            clock.add(100);
            let origin = sender.exchange(17, &decode(&case["Body"]));
            assert!(named_frames(&origin).is_empty());
            assert!(named_frames(&recipient.probe()).is_empty());
        }
    }
    let role = &cases[0];
    let adventure = &cases[4];
    let block = recipient.exchange(118, &[bytes("PeerOne"), vec![99], bytes("")].concat());
    assert!(
        block
            .iter()
            .any(|f| f[0] == 1 && op(f) == 118 && f[16] == 1)
    );
    clock.add(300);
    verify_delivery(&mut sender, &mut recipient, role, false);
    let remove = recipient.exchange(119, &[bytes("PeerOne"), vec![0], bytes("")].concat());
    assert!(
        remove
            .iter()
            .any(|f| f[0] == 1 && op(f) == 119 && f[16] == 1)
    );
    clock.add(300);
    verify_delivery(&mut sender, &mut recipient, role, true);
    let _ = recipient.exchange(7, &[]);
    clock.add(300);
    verify_delivery(&mut sender, &mut recipient, role, false);
    recipient.select_town(1);
    clock.add(300);
    verify_delivery(&mut sender, &mut recipient, role, false);
    clock.add(300);
    verify_delivery(&mut sender, &mut recipient, adventure, true);
    let peer_id = store
        .characters("privacy_peer")
        .unwrap()
        .iter()
        .find(|r| r.slot == 0)
        .unwrap()
        .id;
    let mut globals = store.world_globals().unwrap();
    globals["SocialAccounts"]["privacy_peer"] =
        json!({"Blocks":null,"Standing":{(peer_id.to_string()):300}});
    sql.exec_drop(
        "UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1",
        params! {"globals"=>globals.to_string()},
    )
    .unwrap();
    clock.add(300);
    let restricted = sender.exchange(17, &decode(&adventure["Body"]));
    assert!(named_frames(&restricted).is_empty());
    assert_eq!(restricted.iter().filter(|f| op(f) == 488).count(), 2);
    assert!(named_frames(&recipient.probe()).is_empty());
    println!(
        "NAMED_CHAT_NATIVE_PASS cases={} recipient_privacy=true generation=true rate=true",
        cases.len()
    );
}
