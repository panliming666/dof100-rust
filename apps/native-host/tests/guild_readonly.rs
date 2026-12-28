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

fn read(
    client: &mut Client,
    store: &NativeMysqlStore,
    opcode: u16,
    request: &[u8],
) -> Vec<Vec<u8>> {
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let (_, roster) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    let frames = client.exchange(opcode, request);
    assert_eq!(
        store.world_revision().unwrap(),
        before,
        "query C{opcode} wrote a revision"
    );
    assert!(
        store.world_globals().unwrap() == globals,
        "query C{opcode} modified globals"
    );
    let (_, after) = store
        .account_snapshot_with_all_characters(&client.account)
        .unwrap();
    assert!(roster == after, "query C{opcode} modified roles");
    frames
}
fn indexed(id: u32) -> Vec<u8> {
    let mut body = vec![0; 13];
    body.extend(id.to_le_bytes());
    body.extend([0, 0]);
    body
}
fn panel(client: &mut Client, store: &NativeMysqlStore, source: &Value) {
    for row in source["Circles"].as_array().unwrap() {
        let frames = read(
            client,
            store,
            1775,
            &indexed(row["Id"].as_u64().unwrap() as u32),
        );
        ack(&frames, 1775, &decode(&row["Body"]));
    }
    let frames = read(client, store, 1294, &[0; 4]);
    let expected = decode(&source["Envelopes"]);
    ack(&frames, 1294, &expected);
    for row in source["History"].as_array().unwrap() {
        let frames = read(
            client,
            store,
            1296,
            &indexed(row["Id"].as_u64().unwrap() as u32),
        );
        ack(&frames, 1296, &decode(&row["Body"]));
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
#[derive(PartialEq)]
struct HallRaw {
    accounts: Vec<String>,
    characters: Vec<String>,
    world: Vec<(i64, String)>,
}
fn hall_raw(sql: &mut Conn) -> HallRaw {
    HallRaw {
        accounts: sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap(),
        characters: sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap(),
        world: sql
            .query("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap(),
    }
}
#[track_caller]
fn hall_query(
    client: &mut Client,
    store: &NativeMysqlStore,
    sql: &mut Conn,
    request: &[u8],
    expected: Option<&Value>,
) {
    let _ = client.probe();
    let before = hall_raw(sql);
    let frames = read(client, store, 1761, request);
    assert!(
        before == hall_raw(sql),
        "hall query changed physical records"
    );
    if let Some(expected) = expected.filter(|value| value["Ready"] == true) {
        ack(&frames, 1761, &[1]);
        let packets = expected["Packets"].as_array().unwrap();
        assert_eq!(packets.len(), 6);
        assert_eq!(frames.len(), packets.len() + 1);
        for packet in packets {
            let opcode = packet["Opcode"].as_u64().unwrap() as u16;
            assert_eq!(
                body(&frames, 0, opcode).unwrap(),
                decode(&packet["Body"]),
                "hall N{opcode}"
            );
        }
    } else {
        ack(&frames, 1761, &[0, 34, 0]);
        assert_eq!(frames.len(), 1, "rejected hall emitted additional data");
    }
}
fn no_hall_notice(client: &mut Client) {
    let frames = client.probe();
    assert!(!frames.iter().any(|f| {
        f[0] == 0
            && matches!(
                op(f),
                13 | 14 | 70 | 127 | 283 | 1714 | 1819 | 1821 | 1822 | 1912 | 1914
            )
    }));
}
#[test]
#[ignore = "pinned C# guild read-only circle details and stored envelope views; isolated native TCP/MySQL"]
fn source_guild_circle_and_envelope_readonly_privacy() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_GUILD_READONLY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_GUILD_READONLY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_guild_readonly_rust_")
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

    let (mut owner, _) = open(&auth, address, "view_owner", "aabbccddee10", now);
    let (mut member, _) = open(&auth, address, "view_member", "aabbccddee11", now);
    let (mut other, _) = open(&auth, address, "view_other", "aabbccddee12", now);
    let (mut guest, _) = open(&auth, address, "view_guest", "aabbccddee13", now);
    let panels = &source["Panels"];
    panel(&mut owner, &store, &panels["view_owner"]);
    panel(&mut member, &store, &panels["view_member"]);
    panel(&mut other, &store, &panels["view_other"]);
    let expected = decode(&panels["view_owner"]["Envelopes"]);
    assert_eq!(
        u32::from_le_bytes(expected[11..15].try_into().unwrap()),
        500
    );
    for (opcode, request, fail) in [
        (1775, indexed(1), vec![0, 34, 0]),
        (1296, indexed(1), vec![0, 34, 0, 0, 0, 0, 0]),
        (1294, vec![], vec![0, 34, 0, 0, 0, 0, 0]),
    ] {
        let frames = read(&mut guest, &store, opcode, &request);
        ack(&frames, opcode, &fail);
    }
    let mut invalid = indexed(1);
    *invalid.last_mut().unwrap() = 1;
    for (opcode, request, fail) in [
        (1775, vec![0; 16], vec![0, 34, 0]),
        (1775, invalid.clone(), vec![0, 34, 0]),
        (1296, invalid, vec![0, 34, 0, 0, 0, 0, 0]),
        (1294, vec![1], vec![0, 34, 0, 0, 0, 0, 0]),
    ] {
        let frames = read(&mut owner, &store, opcode, &request);
        ack(&frames, opcode, &fail);
    }
    let _ = owner.exchange(7, &[]);
    drop(owner);
    let (mut owner, _) = open(&auth, address, "view_owner", "aabbccddee10", now);
    panel(&mut owner, &store, &panels["view_owner"]);
    let expected: Value = serde_json::from_str(initial["Globals"].as_str().unwrap()).unwrap();
    let actual = store.world_globals().unwrap();
    for id in ["1", "2"] {
        let before = &expected["Guilds"]["Groups"][id]["Extension"];
        let after = &actual["Guilds"]["Groups"][id]["Extension"];
        assert!(
            before["Envelopes"] == after["Envelopes"],
            "stored envelope history changed"
        );
        assert!(
            before["Circles"] == after["Circles"],
            "stored guild circles changed"
        );
    }
    assert!(
        expected["Guilds"]["EnvelopeAccounts"] == actual["Guilds"]["EnvelopeAccounts"],
        "stored account aggregate changed"
    );
    let (mut safe, _) = open(&auth, address, "view_safe", "aabbccddee44", now);
    let halls = &source["Halls"];
    assert_eq!(halls.as_object().unwrap().len(), 5);
    for client in [&mut owner, &mut member, &mut other, &mut guest, &mut safe] {
        let _ = client.probe();
    }
    // Ordinary member may read the hall despite another member's due
    // personal pending craft. Its actual owner cannot use this read-only
    // route to complete work, nor can the separate guild with global work.
    hall_query(
        &mut member,
        &store,
        &mut sql,
        &[],
        Some(&halls["view_member"]),
    );
    hall_query(
        &mut safe,
        &store,
        &mut sql,
        &[0; 8],
        Some(&halls["view_safe"]),
    );
    for client in [&mut owner, &mut other, &mut guest] {
        no_hall_notice(client);
    }
    hall_query(
        &mut owner,
        &store,
        &mut sql,
        &[],
        Some(&halls["view_owner"]),
    );
    hall_query(
        &mut other,
        &store,
        &mut sql,
        &[],
        Some(&halls["view_other"]),
    );
    hall_query(
        &mut guest,
        &store,
        &mut sql,
        &[],
        Some(&halls["view_guest"]),
    );
    hall_query(&mut safe, &store, &mut sql, &[0, 1, 0], None);
    hall_query(&mut safe, &store, &mut sql, &[], Some(&halls["view_safe"]));
    let _ = safe.exchange(7, &[]);
    hall_query(&mut safe, &store, &mut sql, &[], None);
    let _ = safe.select_town(0);
    hall_query(&mut safe, &store, &mut sql, &[], Some(&halls["view_safe"]));
    for client in [&mut owner, &mut member, &mut other, &mut guest] {
        let _ = client.probe();
    }
    // Both legitimate same-guild readers already passed the Town projection.
    // Reuse the established ordinary-entry path and reject source-known reads
    // outside Town, with the same source error bodies and no state changes.
    enter_ordinary(&mut owner);
    enter_ordinary(&mut member);
    hall_query(&mut member, &store, &mut sql, &[], None);
    let _ = other.probe();
    let _ = guest.probe();
    for client in [&mut owner, &mut member] {
        for (opcode, request, fail) in [
            (1775, indexed(1), vec![0, 34, 0]),
            (1296, indexed(1), vec![0, 34, 0, 0, 0, 0, 0]),
            (1294, vec![0; 4], vec![0, 34, 0, 0, 0, 0, 0]),
        ] {
            let frames = read(client, &store, opcode, &request);
            ack(&frames, opcode, &fail);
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
    // Leave only the valid reader connected; its existing normal re-entry
    // handles daily state first. The subsequent expired-contract projection
    // must not debit, extend, deliver, or write any records.
    for client in [&mut owner, &mut member, &mut other, &mut guest, &mut safe] {
        let _ = client.exchange(7, &[]);
    }
    drop((owner, member, other, guest));
    let expired_at = source["ExpiredAt"].as_u64().unwrap();
    assert!(expired_at * 1000 > now);
    clock.0.store(expired_at * 1000, Ordering::SeqCst);
    let _ = safe.select_town(0);
    hall_query(
        &mut safe,
        &store,
        &mut sql,
        &[],
        Some(&source["ExpiredHall"]),
    );
    println!(
        "GUILD_READONLY_NATIVE_PASS panels=3 capped=500 read-only=true sender_town=true guard_queries=6 hall_views=6 hall_queries=11"
    );
}
