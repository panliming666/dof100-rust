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
fn chat(text: &str) -> Vec<u8> {
    let mut body = vec![2, 0, 0, 0, 0, 0, 0];
    body.extend(encoded(text));
    body
}
fn request(group: u8, name: &str) -> Vec<u8> {
    let mut body = vec![group];
    body.extend(encoded(name));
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
fn detail(frames: &[Vec<u8>], expected: &str) {
    let mut text = vec![2];
    text.extend(encoded(expected));
    assert_eq!(body(frames, 0, 488).unwrap(), text);
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 17));
}
fn physical(store: &NativeMysqlStore, before: i64, case: &Value) {
    let expected: Value = serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(
        store.world_globals().unwrap()["Guilds"],
        expected["Guilds"],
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
fn exited(frames: &[Vec<u8>]) {
    assert_eq!(body(frames, 0, 127).unwrap(), [0]);
    assert!(body(frames, 0, 151).unwrap().is_empty());
}
fn exit(
    client: &mut Client,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    request: &[u8],
    chat_mode: bool,
) -> Vec<Vec<u8>> {
    let before = store.world_revision().unwrap();
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("CREATE TRIGGER guild_exit_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild exit fault'").unwrap();
    }
    let frames = client.exchange(if chat_mode { 17 } else { 153 }, request);
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("DROP TRIGGER guild_exit_fault").unwrap();
    }
    if chat_mode {
        assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 17));
    } else {
        ack(&frames, 153, &decode(&case["Ack"]));
    }
    feedback(&frames, case);
    physical(store, before, case);
    frames
}
fn reapply(client: &mut Client, store: &NativeMysqlStore, case: &Value) {
    let before = store.world_revision().unwrap();
    let frames = client.exchange(348, &encoded("青云Guild1"));
    ack(&frames, 348, &decode(&case["Ack"]));
    feedback(&frames, case);
    physical(store, before, case);
}
fn owner_view(owner: &mut Client, case: &Value) {
    assert_eq!(body(&owner.probe(), 0, 70).unwrap(), decode(&case["Info"]));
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
fn no_membership_notice(frames: &[Vec<u8>]) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 70 | 127 | 151 | 488))
    );
}
#[test]
#[ignore = "pinned C# guild exit and grade authority; isolated native TCP/MySQL"]
fn source_guild_exit_kick_rank_and_service_day_cooldown() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_EXIT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_EXIT_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_exit_rust_")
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

    let (mut owner, _) = open(&auth, address, "guild_owner", "aabbccddee10", now);
    let (mut other, _) = open(&auth, address, "guild_other", "aabbccddee11", now);
    let (mut deputy, _) = open(&auth, address, "guild_deputy", "aabbccddee12", now);
    let (mut peer, _) = open(&auth, address, "guild_peer", "aabbccddee13", now);
    let (mut member, _) = open(&auth, address, "guild_member", "aabbccddee14", now);
    let (mut leave, _) = open(&auth, address, "guild_leave", "aabbccddee15", now);
    let (mut chatter, _) = open(&auth, address, "guild_chat", "aabbccddee16", now);
    // The initial source state permits these ordinary lower-grade expel and
    // voluntary leave actions (source cases 6, 8, 10). Enter a genuine ordinary
    // solo dungeon instead, without changing any authority or identity.
    detail(
        &chatter.exchange(17, &chat("退出公会")),
        "次日 6 点前无法重新加入。60 秒内输入“确认退会 青云Guild1”继续。",
    );
    for client in [&mut deputy, &mut leave, &mut chatter] {
        enter_ordinary(client);
    }
    for client in [
        &mut owner,
        &mut other,
        &mut deputy,
        &mut peer,
        &mut member,
        &mut leave,
        &mut chatter,
    ] {
        let _ = client.probe();
    }
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let accounts = [
        "guild_owner",
        "guild_other",
        "guild_deputy",
        "guild_peer",
        "guild_member",
        "guild_leave",
        "guild_chat",
    ];
    let rosters = accounts
        .iter()
        .map(|account| {
            store
                .account_snapshot_with_all_characters(account)
                .unwrap()
                .1
        })
        .collect::<Vec<_>>();
    let rejected = deputy.exchange(153, &request(99, "GuildMember"));
    ack(&rejected, 153, &[0, 106, 0]);
    no_membership_notice(&rejected);
    let rejected = leave.exchange(153, &request(0, ""));
    ack(&rejected, 153, &[0, 106, 0]);
    no_membership_notice(&rejected);
    let frames = deputy.exchange(17, &chat("公会移除 GuildMember"));
    assert!(body(&frames, 1, 17).is_none());
    no_membership_notice(&frames);
    for text in ["确认退会 青云Guild1", "退出公会"] {
        let frames = chatter.exchange(17, &chat(text));
        assert!(body(&frames, 1, 17).is_none());
        no_membership_notice(&frames);
    }
    for client in [&mut owner, &mut other, &mut peer, &mut member] {
        no_membership_notice(&client.probe());
    }
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
    for (account, initial) in accounts.iter().zip(rosters) {
        let (_, roster) = store.account_snapshot_with_all_characters(account).unwrap();
        assert!(roster == initial);
    }
    for client in [&mut deputy, &mut leave, &mut chatter] {
        let _ = client.exchange(7, &[]);
        let _ = client.select_town(0);
    }
    for client in [
        &mut owner,
        &mut other,
        &mut deputy,
        &mut peer,
        &mut member,
        &mut leave,
        &mut chatter,
    ] {
        let _ = client.probe();
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    ack(
        &owner.exchange(153, &request(1, "GuildOwner")),
        153,
        &[0, 106, 0],
    );
    let _ = exit(
        &mut owner,
        &store,
        &mut sql,
        &cases[0],
        &request(99, "GuildOwner"),
        false,
    );
    let _ = exit(
        &mut member,
        &store,
        &mut sql,
        &cases[1],
        &chat("公会移除 GuildOwner"),
        true,
    );
    let _ = exit(
        &mut deputy,
        &store,
        &mut sql,
        &cases[2],
        &request(99, "GuildPeer"),
        false,
    );
    let _ = exit(
        &mut deputy,
        &store,
        &mut sql,
        &cases[3],
        &request(99, "GuildOwner"),
        false,
    );
    let _ = exit(
        &mut deputy,
        &store,
        &mut sql,
        &cases[4],
        &request(99, "GuildOther"),
        false,
    );
    let _ = exit(
        &mut deputy,
        &store,
        &mut sql,
        &cases[5],
        &request(99, "GuildMember"),
        false,
    );
    assert!(body(&member.probe(), 0, 151).is_none());
    let _ = exit(
        &mut deputy,
        &store,
        &mut sql,
        &cases[6],
        &request(99, "GuildMember"),
        false,
    );
    exited(&member.probe());
    owner_view(&mut owner, &cases[6]);
    assert_eq!(
        body(&member.exchange(352, &[]), 1, 352).unwrap(),
        [0, 23, 0]
    );
    reapply(&mut member, &store, &cases[7]);
    let _ = owner.probe();
    let frames = exit(
        &mut leave,
        &store,
        &mut sql,
        &cases[8],
        &request(0, ""),
        false,
    );
    exited(&frames);
    owner_view(&mut owner, &cases[8]);
    reapply(&mut leave, &store, &cases[9]);
    let before = store.world_revision().unwrap();
    detail(
        &chatter.exchange(17, &chat("退出公会")),
        "次日 6 点前无法重新加入。60 秒内输入“确认退会 青云Guild1”继续。",
    );
    detail(
        &chatter.exchange(17, &chat("确认退会 OtherGuild")),
        "确认已失效，请重新核对公会名。",
    );
    let _ = chatter.exchange(17, &chat("退出公会"));
    clock.1.fetch_add(60_001, Ordering::SeqCst);
    detail(
        &chatter.exchange(17, &chat("确认退会 青云Guild1")),
        "确认已失效，请重新核对公会名。",
    );
    assert_eq!(store.world_revision().unwrap(), before);
    let _ = chatter.exchange(17, &chat("退出公会"));
    let frames = exit(
        &mut chatter,
        &store,
        &mut sql,
        &cases[10],
        &chat("确认退会 青云Guild1"),
        true,
    );
    exited(&frames);
    owner_view(&mut owner, &cases[10]);
    // Isolate the next service-day application from independent refreshes
    // on the other previously selected synthetic roles.
    for client in [
        &mut owner,
        &mut other,
        &mut deputy,
        &mut peer,
        &mut member,
        &mut chatter,
    ] {
        let _ = client.exchange(7, &[]);
    }
    drop((owner, other, deputy, peer, member, chatter));
    clock.0.fetch_add(86_400_000, Ordering::SeqCst);
    let _ = leave.probe();
    let _ = leave.probe();
    reapply(&mut leave, &store, &cases[11]);
    println!(
        "GUILD_EXIT_NATIVE_PASS cases=12 hierarchy=true cooldown=true peer=true sender_town=true guard_inputs=5"
    );
}
