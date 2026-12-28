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

fn body(frames: &[Vec<u8>], class: u8, opcode: u16) -> Option<&[u8]> {
    frames
        .iter()
        .rfind(|f| f[0] == class && op(f) == opcode)
        .map(|f| &f[16..])
}
fn ack(frames: &[Vec<u8>], opcode: u16, expected: &[u8]) {
    assert_eq!(body(frames, 1, opcode).unwrap(), expected);
}

fn query(client: &mut Client, store: &NativeMysqlStore, code: u16, body: &[u8]) -> Vec<Vec<u8>> {
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let (_, roster) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    let frames = client.exchange(code, body);
    assert_eq!(
        store.world_revision().unwrap(),
        before,
        "query C{code} changed revision"
    );
    assert!(
        store.world_globals().unwrap() == globals,
        "query C{code} changed globals"
    );
    let (_, after) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    assert!(after == roster, "query C{code} changed roster");
    frames
}
fn expected_info(frames: &[Vec<u8>], panel: &Value) {
    assert_eq!(body(frames, 0, 70).unwrap(), decode(&panel["Info"]));
}
fn panels(client: &mut Client, store: &NativeMysqlStore, panel: &Value) {
    let frames = query(client, store, 74, &[]);
    expected_info(&frames, panel);
    assert!(body(&frames, 1, 74).is_none());
    let frames = query(client, store, 339, &1u32.to_le_bytes());
    expected_info(&frames, panel);
    ack(&frames, 339, &[1]);
    let mut request = 0xa1b2c3d4u32.to_le_bytes().to_vec();
    request.extend([0; 3]);
    let frames = query(client, store, 140, &request);
    expected_info(&frames, panel);
    let pages = panel["Pages"].as_array().unwrap();
    assert_eq!(pages.len(), 2);
    for page in pages {
        let op = page["Opcode"].as_u64().unwrap() as u16;
        ack(&frames, op, &decode(&page["Body"]));
    }
    for legacy in panel["Legacy"].as_array().unwrap() {
        let opcode = legacy["Opcode"].as_u64().unwrap() as u16;
        let frames = query(client, store, opcode, &[]);
        ack(&frames, opcode, &decode(&legacy["Body"]));
    }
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
fn chat_request(mode: u8, text: &str) -> Vec<u8> {
    let encoded = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(text)
        .unwrap();
    let mut body = vec![mode, 0, 0, 0, 0, 0, 0];
    body.extend((encoded.len() as u32).to_le_bytes());
    body.extend(encoded);
    body
}
fn chat_line(kind: u8, encoded: &Value) -> Vec<u8> {
    let data = decode(encoded);
    let mut body = vec![kind];
    body.extend((data.len() as u32).to_le_bytes());
    body.extend(data);
    body
}
#[track_caller]
fn chat_silent(frames: &[Vec<u8>]) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 12 | 70 | 488))
    );
}
#[track_caller]
fn rejected_alias_notice(frames: &[Vec<u8>]) {
    assert!(body(frames, 1, 17).is_none());
    assert!(body(frames, 0, 12).is_none() && body(frames, 0, 70).is_none());
    // Existing reserved-command fallback: the malformed wire shape never
    // becomes a guild read and does not broadcast ordinary chat.
    let request = chat_request(2, "该聊天指令暂未开放。");
    let mut detail = vec![2];
    detail.extend_from_slice(&request[7..]);
    let mut summary = detail.clone();
    summary[0] = 3;
    let messages = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .map(|f| f[16..].to_vec())
        .collect::<Vec<_>>();
    assert_eq!(messages, vec![detail, summary]);
}

#[track_caller]
fn chat_view(
    client: &mut Client,
    store: &NativeMysqlStore,
    mode: u8,
    status: bool,
    source: &Value,
) {
    let text = if status {
        "公会信息"
    } else {
        "公会成员"
    };
    let frames = query(client, store, 17, &chat_request(mode, text));
    assert!(body(&frames, 1, 17).is_none());
    assert!(body(&frames, 0, 12).is_none());
    let messages = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .map(|f| f[16..].to_vec())
        .collect::<Vec<_>>();
    if status {
        assert_eq!(
            messages,
            vec![
                chat_line(2, &source["Status"]),
                chat_line(3, &source["Status"])
            ]
        );
        if source["Info"].is_null() {
            assert!(body(&frames, 0, 70).is_none());
        } else {
            assert_eq!(body(&frames, 0, 70).unwrap(), decode(&source["Info"]));
        }
    } else {
        let expected = source["Members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| chat_line(2, line))
            .collect::<Vec<_>>();
        assert_eq!(messages, expected);
        assert!(body(&frames, 0, 70).is_none());
    }
}
#[test]
#[ignore = "pinned C# guild read-only panels and pagination; isolated native TCP/MySQL"]
fn source_guild_member_panels_pagination_and_privacy() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_PANEL_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_PANEL_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_panel_rust_")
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

    let (mut owner, _) = open(&auth, address, "panel_owner", "aabbccddee10", now);
    let (mut member, _) = open(&auth, address, "panel_member", "aabbccddee11", now);
    let (mut other, _) = open(&auth, address, "panel_other", "aabbccddee12", now);
    let (mut guest, _) = open(&auth, address, "panel_guest", "aabbccddee13", now);
    panels(&mut owner, &store, &source["Online"]);
    panels(&mut member, &store, &source["Member"]);
    let views = &source["ChatViews"];
    assert_eq!(views.as_object().unwrap().len(), 5);
    for client in [&mut owner, &mut member, &mut other, &mut guest] {
        let _ = client.probe();
    }
    chat_view(&mut owner, &store, 2, false, &views["Owner"]);
    chat_view(&mut owner, &store, 2, true, &views["Owner"]);
    for client in [&mut member, &mut other, &mut guest] {
        chat_silent(&client.probe());
    }
    chat_view(&mut member, &store, 3, false, &views["Member"]);
    chat_view(&mut member, &store, 3, true, &views["Member"]);
    for client in [&mut owner, &mut other, &mut guest] {
        chat_silent(&client.probe());
    }
    chat_view(&mut other, &store, 2, false, &views["Other"]);
    chat_view(&mut other, &store, 2, true, &views["Other"]);
    chat_view(&mut guest, &store, 2, false, &views["Guest"]);
    chat_view(&mut guest, &store, 2, true, &views["Guest"]);
    for client in [&mut owner, &mut member] {
        chat_silent(&client.probe());
    }
    let mut malformed = chat_request(2, "公会成员");
    malformed.push(0);
    rejected_alias_notice(&query(&mut owner, &store, 17, &malformed));
    let _ = owner.exchange(7, &[]);
    chat_silent(&query(&mut owner, &store, 17, &chat_request(2, "公会信息")));
    let _ = owner.select_town(1);
    chat_view(&mut owner, &store, 2, false, &views["Alt"]);
    chat_view(&mut owner, &store, 3, true, &views["Alt"]);
    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(0);
    for client in [&mut owner, &mut member, &mut other, &mut guest] {
        let _ = client.probe();
    }

    for (client, opcode, request) in [
        (&mut owner, 74, 2u32.to_le_bytes().to_vec()),
        (&mut other, 339, 1u32.to_le_bytes().to_vec()),
        (&mut guest, 67, vec![]),
    ] {
        let frames = query(client, &store, opcode, &request);
        ack(&frames, opcode, &[0, 106, 0]);
        assert!(body(&frames, 0, 70).is_none());
    }
    for (opcode, request) in [
        (140, vec![0; 3]),
        (140, vec![1; 5]),
        (67, vec![0; 9]),
        (339, vec![0; 3]),
    ] {
        let frames = query(&mut owner, &store, opcode, &request);
        ack(&frames, opcode, &[0, 106, 0]);
        assert!(body(&frames, 0, 70).is_none());
    }
    let frames = query(&mut owner, &store, 67, &2u32.to_le_bytes());
    ack(&frames, 67, &decode(&source["Online"]["Legacy"][0]["Body"]));
    let _ = member.exchange(7, &[]);
    drop(member);
    panels(&mut owner, &store, &source["Offline"]);
    let (mut member, _) = open(&auth, address, "panel_member", "aabbccddee11", now);
    let _ = member.probe();
    panels(&mut owner, &store, &source["Online"]);
    let expected: Value = serde_json::from_str(initial["Globals"].as_str().unwrap()).unwrap();
    assert!(store.world_globals().unwrap()["Guilds"] == expected["Guilds"]);
    enter_ordinary(&mut owner);
    enter_ordinary(&mut member);
    let _ = other.probe();
    let _ = guest.probe();
    for client in [&mut owner, &mut member] {
        let _ = client.probe();
        chat_silent(&query(client, &store, 17, &chat_request(2, "公会成员")));
        chat_silent(&query(client, &store, 17, &chat_request(3, "公会信息")));
        let mut page = 0xa1b2c3d4u32.to_le_bytes().to_vec();
        page.extend([0; 3]);
        let requests = [
            (74, vec![]),
            (339, 1u32.to_le_bytes().to_vec()),
            (140, page),
            (67, vec![]),
            (139, vec![]),
            (141, vec![]),
            (1447, vec![]),
            (1448, vec![]),
        ];
        for (opcode, request) in requests {
            let frames = query(client, &store, opcode, &request);
            ack(&frames, opcode, &[0, 106, 0]);
            assert_eq!(
                frames
                    .iter()
                    .filter(|f| f[0] == 1 && op(f) == opcode)
                    .count(),
                1
            );
            assert!(
                !frames
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 70 | 127 | 1912 | 1914))
            );
        }
    }
    for client in [&mut other, &mut guest] {
        let frames = client.probe();
        assert!(
            !frames
                .iter()
                .any(|f| f[0] == 0 && matches!(op(f), 70 | 127 | 1912 | 1914))
        );
    }
    println!(
        "GUILD_PANEL_NATIVE_PASS members=67 pages=2 privacy=true persistence=true sender_town=true guard_queries=16 chat_views=5 chat_aliases=10"
    );
}
