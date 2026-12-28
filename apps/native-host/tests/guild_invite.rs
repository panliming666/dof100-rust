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
    let game_password = std::env::var("GAME_FIXTURE_PASSWORD").unwrap();
    let login =
        serde_json::to_vec(&json!({"account":account,"password":game_password,"mac":mac})).unwrap();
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

fn request(name: &str) -> Vec<u8> {
    let data = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(name)
        .unwrap();
    let mut body = vec![99];
    body.extend((data.len() as u32).to_le_bytes());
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
fn invite(owner: &mut Client, target: &mut Client, name: &str, expected: &Value) {
    ack(&owner.exchange(151, &request(name)), 151, &[1]);
    assert_eq!(body(&target.probe(), 0, 147).unwrap(), decode(expected));
}
fn result(owner: &mut Client, expected: &Value) {
    assert_eq!(body(&owner.probe(), 0, 148).unwrap(), decode(expected));
}
fn source_join(
    owner: &mut Client,
    target: &mut Client,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    name: &str,
    case: &Value,
) {
    let before = store.world_revision().unwrap();
    invite(owner, target, name, &case["Invite"]);
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("CREATE TRIGGER guild_invite_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild invitation fault'").unwrap();
    }
    let frames = target.exchange(152, &[1]);
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("DROP TRIGGER guild_invite_fault").unwrap();
    }
    ack(&frames, 152, &decode(&case["Ack"]));
    result(owner, &case["Result"]);
    if !case["Entered"].is_null() {
        assert_eq!(body(&frames, 0, 58).unwrap(), decode(&case["Entered"]));
    }
    if !case["Info"].is_null() {
        assert_eq!(body(&frames, 0, 70).unwrap(), decode(&case["Info"]));
    }
    let expected: Value = serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(store.world_globals().unwrap()["Guilds"], expected["Guilds"]);
    assert_eq!(
        store.world_revision().unwrap() - before,
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap()
    );
}
#[test]
#[ignore = "pinned C# guild invitations and isolated native TCP/MySQL; GitHub Actions only"]
fn source_guild_invites_current_roles_reservations_and_join() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_INVITE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_INVITE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_invite_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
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
    let (_other, _) = open(&auth, address, "guild_other", "aabbccddee11", now);
    let (mut peer, _) = open(&auth, address, "guild_peer", "aabbccddee12", now);
    let (mut third, _) = open(&auth, address, "guild_third", "aabbccddee13", now);
    let (mut candidate, _) = open(&auth, address, "guild_candidate", "aabbccddee14", now);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    ack(&peer.exchange(151, &request("GuildCand")), 151, &[0, 36, 0]);
    ack(
        &owner.exchange(151, &request("GuildOther")),
        151,
        &[0, 39, 0],
    );
    ack(&owner.exchange(151, &request("guildcand")), 151, &[0, 3, 0]);
    ack(
        &candidate.exchange(151, &request("GuildThird")),
        151,
        &[0, 36, 0],
    );
    let mut bad = request("GuildCand");
    bad[0] = 1;
    ack(&owner.exchange(151, &bad), 151, &[0, 3, 0]);
    assert!(body(&candidate.exchange(152, &[0]), 1, 152).is_none());
    invite(
        &mut owner,
        &mut candidate,
        "GuildCand",
        &source["FirstInvite"],
    );
    ack(
        &owner.exchange(151, &request("GuildThird")),
        151,
        &[0, 103, 0],
    );
    ack(&candidate.exchange(152, &[2]), 152, &[0, 103, 0]);
    assert!(body(&candidate.exchange(152, &[0]), 1, 152).is_none());
    result(&mut owner, &source["DeclineCandidate"]);
    invite(
        &mut owner,
        &mut candidate,
        "GuildCand",
        &source["FirstInvite"],
    );
    clock.1.fetch_add(15_001, Ordering::SeqCst);
    ack(&candidate.exchange(152, &[1]), 152, &[0, 103, 0]);
    result(&mut owner, &source["DeclineCandidate"]);
    assert_eq!(store.world_revision().unwrap(), before);
    invite(&mut owner, &mut third, "GuildThird", &source["FirstInvite"]);
    let _ = third.exchange(7, &[]);
    let _ = third.select_town(0);
    let after_switch = store.world_revision().unwrap();
    ack(&third.exchange(152, &[1]), 152, &[0, 103, 0]);
    assert!(
        body(&owner.probe(), 0, 148).is_none(),
        "old role generation invitation was cleared"
    );
    assert_eq!(store.world_globals().unwrap()["Guilds"], globals["Guilds"]);
    assert_eq!(store.world_revision().unwrap(), after_switch);
    source_join(
        &mut owner,
        &mut candidate,
        &store,
        &mut sql,
        "GuildCand",
        &cases[0],
    );
    source_join(
        &mut owner,
        &mut candidate,
        &store,
        &mut sql,
        "GuildCand",
        &cases[1],
    );
    ack(
        &owner.exchange(151, &request("GuildCand")),
        151,
        &[0, 39, 0],
    );
    ack(
        &candidate.exchange(151, &request("GuildThird")),
        151,
        &[0, 36, 0],
    );
    source_join(
        &mut owner,
        &mut third,
        &store,
        &mut sql,
        "GuildThird",
        &cases[2],
    );
    assert_eq!(body(&third.exchange(352, &[]), 1, 352).unwrap(), [0, 23, 0]);
    // Defense regression using the same legitimate ordinary-entry fixture as
    // game_guild_ranking_detail_proof.rs, not a fabricated session phase.
    let (mut guest, _) = open(&auth, address, "guild_guest", "aabbccddee15", now);
    for (op, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        let _ = owner.exchange(op, body);
    }
    let entered = owner.exchange(16, &[3, 0, 0, 0, 0]);
    assert!(body(&entered, 1, 16).is_some_and(|p| p.first() == Some(&1)));
    ack(&owner.exchange(37, &[]), 37, &[1]);
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let _ = guest.probe();
    ack(
        &owner.exchange(151, &request("GuildGuest")),
        151,
        &[0, 3, 0],
    );
    assert!(body(&guest.probe(), 0, 147).is_none());
    ack(&guest.exchange(152, &[1]), 152, &[0, 103, 0]);
    assert!(body(&owner.probe(), 0, 148).is_none());
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
    println!(
        "GUILD_INVITE_NATIVE_PASS cases=3 reservations=true expiry=true decline=true generation=true sender_town=true"
    );
}
