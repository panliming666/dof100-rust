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
fn ack(frames: &[Vec<u8>], opcode: u16, case: &Value) {
    assert_eq!(
        body(frames, 1, opcode).unwrap(),
        decode(&case["Ack"]),
        "{}",
        case["Label"]
    );
}
fn assert_pending(frames: &[Vec<u8>], case: &Value) {
    if !case["Pending"].is_null() {
        assert_eq!(
            body(frames, 0, 308).unwrap(),
            decode(&case["Pending"]),
            "{}",
            case["Label"]
        );
    }
}
fn applications(frames: &[Vec<u8>], case: &Value) {
    if !case["List"].is_null() {
        assert_eq!(
            body(frames, 1, 352).unwrap(),
            decode(&case["List"]),
            "{}",
            case["Label"]
        );
    }
}
fn feedback(frames: &[Vec<u8>], case: &Value) {
    if case["Feedback"].is_null() {
        return;
    }
    let data = decode(&case["Feedback"]);
    let mut detail = vec![2];
    detail.extend((data.len() as u32).to_le_bytes());
    detail.extend(data);
    let mut short = detail.clone();
    short[0] = 3;
    let got = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .map(|f| f[16..].to_vec())
        .collect::<Vec<_>>();
    assert_eq!(got, vec![detail, short], "{}", case["Label"]);
}
fn physical(store: &NativeMysqlStore, before: i64, case: &Value) {
    let expected: Value = serde_json::from_str(case["After"]["Globals"].as_str().unwrap()).unwrap();
    assert!(
        store.world_globals().unwrap()["Guilds"] == expected["Guilds"],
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
fn apply(client: &mut Client, leader: &mut Client, store: &NativeMysqlStore, case: &Value) {
    let before = store.world_revision().unwrap();
    let mut request = encoded(case["Name"].as_str().unwrap());
    request.extend(encoded(case["Message"].as_str().unwrap()));
    let frames = client.exchange(348, &request);
    ack(&frames, 348, case);
    assert_pending(&frames, case);
    feedback(&frames, case);
    applications(&leader.probe(), case);
    physical(store, before, case);
}
fn decide(
    client: &mut Client,
    target: Option<&mut Client>,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    actor: u16,
    approve: bool,
) {
    let before = store.world_revision().unwrap();
    let fault = case["Label"] == "sql fault";
    if fault {
        sql.query_drop("CREATE TRIGGER guild_app_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild application fault'").unwrap();
    }
    let mut request = u32::from(actor).to_le_bytes().to_vec();
    if approve {
        request.push(99);
    } else {
        request.extend(99u32.to_le_bytes());
    }
    let opcode = if approve { 350 } else { 351 };
    let frames = client.exchange(opcode, &request);
    if fault {
        sql.query_drop("DROP TRIGGER guild_app_fault").unwrap();
    }
    ack(&frames, opcode, case);
    applications(&frames, case);
    feedback(&frames, case);
    if let Some(target) = target {
        let updates = target.probe();
        assert_pending(&updates, case);
        if !case["Entered"].is_null() {
            assert_eq!(body(&updates, 0, 58).unwrap(), decode(&case["Entered"]));
        }
        if !case["Info"].is_null() {
            assert_eq!(body(&updates, 0, 70).unwrap(), decode(&case["Info"]));
        }
    }
    physical(store, before, case);
}
// Existing lawful ordinary-entry fixture shared with the guild invite guard.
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
    assert_eq!(body(&client.exchange(37, &[]), 1, 37).unwrap(), [1]);
}
fn join_chat(mode: u8, name: &str) -> Vec<u8> {
    let mut body = vec![mode, 0, 0, 0, 0, 0, 0];
    body.extend(encoded(&format!("公会加入 {name}")));
    body
}
fn direct_case(
    client: &mut Client,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    mode: u8,
) {
    let before = store.world_revision().unwrap();
    let mut globals = store.world_globals().unwrap();
    let (snapshot, roster) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("CREATE TRIGGER guild_alt_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated guild account join fault'").unwrap();
    }
    let frames = client.exchange(17, &join_chat(mode, case["Name"].as_str().unwrap()));
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("DROP TRIGGER guild_alt_fault").unwrap();
    }
    assert!(body(&frames, 1, 17).is_none());
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 12 | 13 | 14 | 1714))
    );
    feedback(&frames, case);
    physical(store, before, case);
    let (after, roles) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    assert!(
        serde_json::to_vec(&snapshot.account).unwrap()
            == serde_json::to_vec(&after.account).unwrap()
            && roster == roles
    );
    let after_accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let after_characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    assert!(accounts == after_accounts && characters == after_characters);
    let mut current = store.world_globals().unwrap();
    if case["Success"].as_bool().unwrap() {
        assert_eq!(body(&frames, 0, 58).unwrap(), decode(&case["Entered"]));
        assert_eq!(body(&frames, 0, 70).unwrap(), decode(&case["Info"]));
        assert_eq!(
            body(&frames, 0, 127).unwrap(),
            &[case["Grade"].as_u64().unwrap() as u8]
        );
        globals["Guilds"] = Value::Null;
        current["Guilds"] = Value::Null;
    } else {
        assert!(body(&frames, 0, 58).is_none() && body(&frames, 0, 70).is_none());
        assert!(body(&frames, 0, 127).is_none());
    }
    assert!(current == globals, "non-membership data changed");
}
fn blocked_direct(client: &mut Client, store: &NativeMysqlStore) {
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let (snapshot, roles) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    let frames = client.exchange(17, &join_chat(2, "青云Guild1"));
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 12 | 58 | 70 | 127 | 488))
    );
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
    let (after_snapshot, after) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    assert!(
        roles == after
            && serde_json::to_vec(&snapshot.account).unwrap()
                == serde_json::to_vec(&after_snapshot.account).unwrap()
    );
}
fn no_direct_notice(client: &mut Client) {
    let frames = client.probe();
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 12 | 58 | 70 | 127 | 488))
    );
}
#[test]
#[ignore = "pinned C# guild applications and isolated native TCP/MySQL; GitHub Actions only"]
fn source_applications_decisions_live_and_offline_ownership() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_APP_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_APP_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_app_rust_")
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
    let (mut other, _) = open(&auth, address, "guild_other", "aabbccddee11", now);
    let (mut peer, _) = open(&auth, address, "guild_peer", "aabbccddee12", now);
    let (mut third, _) = open(&auth, address, "guild_third", "aabbccddee13", now);
    let peer_id = source["PeerId"].as_u64().unwrap() as u16;
    let third_id = source["ThirdId"].as_u64().unwrap() as u16;
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 15);
    assert_eq!(
        body(&peer.exchange(347, &encoded("苍月Guild2")), 1, 347).unwrap(),
        decode(&source["InitialDirectory"])
    );
    assert_eq!(
        body(&peer.exchange(737, &encoded("苍月Guild2")), 1, 737).unwrap(),
        decode(&source["Detail"])
    );
    assert_eq!(body(&peer.exchange(352, &[]), 1, 352).unwrap(), [0, 23, 0]);
    assert_eq!(body(&peer.exchange(365, &[]), 0, 308).unwrap(), [0]);
    apply(&mut peer, &mut owner, &store, &cases[0]);
    apply(&mut peer, &mut owner, &store, &cases[1]);
    apply(&mut peer, &mut other, &store, &cases[2]);
    decide(&mut peer, None, &store, &mut sql, &cases[3], third_id, true);
    let before = store.world_revision().unwrap();
    let frames = peer.exchange(349, &2i32.to_le_bytes());
    ack(&frames, 349, &cases[4]);
    assert_pending(&frames, &cases[4]);
    physical(&store, before, &cases[4]);
    decide(
        &mut owner,
        Some(&mut peer),
        &store,
        &mut sql,
        &cases[5],
        peer_id,
        false,
    );
    apply(&mut third, &mut owner, &store, &cases[6]);
    decide(
        &mut owner, None, &store, &mut sql, &cases[7], third_id, true,
    );
    decide(
        &mut owner,
        Some(&mut third),
        &store,
        &mut sql,
        &cases[8],
        third_id,
        true,
    );
    assert_eq!(body(&third.exchange(352, &[]), 1, 352).unwrap(), [0, 23, 0]);
    assert_eq!(body(&third.exchange(365, &[]), 0, 308).unwrap(), [0]);
    apply(&mut peer, &mut owner, &store, &cases[9]);
    decide(
        &mut third, None, &store, &mut sql, &cases[10], peer_id, true,
    );
    let _ = peer.exchange(7, &[]);
    drop(peer);
    decide(
        &mut owner, None, &store, &mut sql, &cases[11], peer_id, true,
    );
    let (mut peer, selected) = open(&auth, address, "guild_peer", "aabbccddee12", now);
    assert!(body(&selected, 0, 58).is_some());
    let expected: Value =
        serde_json::from_str(source["AfterLogin"]["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(store.world_globals().unwrap()["Guilds"], expected["Guilds"]);
    apply(&mut peer, &mut owner, &store, &cases[12]);
    apply(&mut peer, &mut other, &store, &cases[13]);
    assert_eq!(body(&peer.exchange(352, &[]), 1, 352).unwrap(), [0, 23, 0]);
    let (mut guest, _) = open(&auth, address, "guild_guest", "aabbccddee15", now);
    let mut application = encoded(cases[14]["Name"].as_str().unwrap());
    application.extend(encoded(cases[14]["Message"].as_str().unwrap()));
    enter_ordinary(&mut guest);
    let _ = owner.probe();
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    assert_eq!(
        body(&guest.exchange(348, &application), 1, 348).unwrap(),
        [0, 23, 0]
    );
    assert_eq!(
        body(&guest.exchange(737, &encoded("青云Guild1")), 1, 737).unwrap(),
        [0, 23, 0]
    );
    assert!(body(&owner.probe(), 1, 352).is_none());
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
    let _ = guest.exchange(7, &[]);
    let _ = guest.select_town(0);
    apply(&mut guest, &mut owner, &store, &cases[14]);
    enter_ordinary(&mut owner);
    let _ = guest.probe();
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let id = source["GuestId"].as_u64().unwrap() as u32;
    let mut decision = id.to_le_bytes().to_vec();
    decision.push(99);
    assert_eq!(
        body(&owner.exchange(350, &decision), 1, 350).unwrap(),
        [0, 23, 0]
    );
    let mut decision = id.to_le_bytes().to_vec();
    decision.extend(99u32.to_le_bytes());
    assert_eq!(
        body(&owner.exchange(351, &decision), 1, 351).unwrap(),
        [0, 23, 0]
    );
    let updates = guest.probe();
    assert!(
        body(&updates, 0, 58).is_none()
            && body(&updates, 0, 70).is_none()
            && body(&updates, 0, 308).is_none()
    );
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
    let direct = source["DirectCases"].as_array().unwrap();
    assert_eq!(direct.len(), 10);
    // Current unrelated role retains its legitimate application but cannot
    // use the restricted own-account direct membership alias.
    direct_case(&mut guest, &store, &mut sql, &direct[0], 2);
    let _ = owner.exchange(7, &[]);
    blocked_direct(&mut owner, &store);
    let _ = owner.select_town(0);
    direct_case(&mut owner, &store, &mut sql, &direct[1], 2);

    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(1);
    enter_ordinary(&mut owner);
    blocked_direct(&mut owner, &store);
    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(1);
    for client in [&mut owner, &mut peer, &mut third, &mut other, &mut guest] {
        let _ = client.probe();
    }
    for case in &direct[2..5] {
        direct_case(&mut owner, &store, &mut sql, case, 3);
        for client in [&mut peer, &mut third, &mut other, &mut guest] {
            no_direct_notice(client);
        }
    }
    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(2);
    direct_case(&mut owner, &store, &mut sql, &direct[5], 2);
    let (mut full, _) = open(&auth, address, "guild_full", "aabbccddee31", now);
    let _ = full.exchange(7, &[]);
    let _ = full.select_town(1);
    direct_case(&mut full, &store, &mut sql, &direct[6], 2);
    let _ = full.exchange(7, &[]);
    drop(full);

    let _ = owner.exchange(7, &[]);
    let _ = owner.select_town(1);
    for client in [&mut owner, &mut peer, &mut third, &mut other, &mut guest] {
        let _ = client.probe();
    }
    direct_case(&mut owner, &store, &mut sql, &direct[7], 3);
    for client in [&mut peer, &mut third, &mut other, &mut guest] {
        no_direct_notice(client);
    }
    direct_case(&mut owner, &store, &mut sql, &direct[8], 3);
    for (client, key) in [(&mut peer, "PeerInfo"), (&mut third, "ThirdInfo")] {
        let frames = client.probe();
        assert_eq!(body(&frames, 0, 70).unwrap(), decode(&direct[8][key]));
        assert!(body(&frames, 0, 58).is_none() && body(&frames, 0, 127).is_none());
    }
    for client in [&mut other, &mut guest] {
        no_direct_notice(client);
    }
    direct_case(&mut owner, &store, &mut sql, &direct[9], 2);
    for client in [&mut peer, &mut third, &mut other, &mut guest] {
        no_direct_notice(client);
    }
    let _ = owner.exchange(7, &[]);
    let selected = owner.select_town(1);
    assert!(body(&selected, 0, 58).is_some());
    let expected: Value =
        serde_json::from_str(source["AfterAltLogin"]["Globals"].as_str().unwrap()).unwrap();
    assert!(store.world_globals().unwrap()["Guilds"] == expected["Guilds"]);
    println!(
        "GUILD_APP_NATIVE_PASS cases=15 online=true offline=true permissions=true durable=true sender_town=true direct_cases=10 full=300"
    );
}
