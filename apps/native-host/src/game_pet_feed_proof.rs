use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    sync::atomic::{AtomicU64, Ordering},
};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::Acquire))
    }
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 0 {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
fn request(stream: &mut TcpStream, sequence: &mut u16, op: u16, body: &[u8]) {
    let mut bytes = vec![0; 13 + body.len()];
    bytes[0] = 1;
    bytes[1..3].copy_from_slice(&op.to_le_bytes());
    bytes[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    bytes[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    bytes[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&bytes).unwrap();
}
fn barrier(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
    request(stream, seq, 637, &[]);
    let mut out = Vec::new();
    for _ in 0..400 {
        let packet = frame(stream);
        if packet[..3] == [1, 125, 2] {
            return out;
        }
        out.push(packet);
    }
    panic!("missing TCP barrier")
}
fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    mac: &str,
    now: u64,
    index: u8,
    sql: &mut Conn,
    roster_denied: &Value,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    let owner = std::env::var("PET_FEED_TEST_OWNER").unwrap();
    let game_password = std::env::var("PET_FEED_TEST_PASSWORD").unwrap();
    assert!(
        owner
            .strip_prefix("feed_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(game_password.len() == 48 && game_password.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":game_password,"mac":mac}))
                .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut stream);
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|f| f[..3] == [0, 2, 0])
    );
    let before = physical(sql);
    request(&mut stream, &mut seq, 44, &decode(&roster_denied["Body"]));
    let denied = barrier(&mut stream, &mut seq);
    let expected = roster_denied["Frames"].as_array().unwrap();
    assert_eq!(denied.len(), expected.len(), "roster denial frame count");
    for (got, want) in denied.iter().zip(expected) {
        let want = decode(want);
        assert_eq!(&got[..7], &want[..7]);
        assert_eq!(&got[13..], &want[13..]);
    }
    assert_eq!(
        physical(sql),
        before,
        "roster denial must not save anything"
    );
    request(&mut stream, &mut seq, 4, &[index, 0]);
    let selected = barrier(&mut stream, &mut seq);
    assert!(selected.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    (stream, seq, selected)
}
fn physical(sql: &mut Conn) -> Vec<Vec<String>> {
    ["SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
      "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
      "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
      "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"]
        .iter().map(|query|sql.query::<String,_>(*query).unwrap()).collect()
}
fn seed(sql: &mut Conn, snap: &Value) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in snap["Accounts"].as_array().unwrap().iter().enumerate() {
        let a: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>a.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snap["Characters"].as_array().unwrap().iter().enumerate() {
        let c = row(raw);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params! {"rev"=>snap["Revision"].as_i64().unwrap(),"globals"=>snap["Globals"].to_string()},
    )
    .unwrap();
}
fn normalized(expected: &Value, deadlines: &BTreeMap<u16, i64>) -> Value {
    let mut snap = expected.clone();
    for raw in snap["Characters"].as_array_mut().unwrap() {
        let id = raw["Id"].as_u64().unwrap() as u16;
        if let Some(deadline) = deadlines.get(&id) {
            let mut state: Value =
                serde_json::from_str(raw["StateJson"].as_str().unwrap()).unwrap();
            assert!(
                state["pet_supply_until"]["24"].is_i64()
                    || state["pet_supply_until"]["24"].is_u64()
            );
            state["pet_supply_until"]["24"] = json!(deadline);
            raw["StateJson"] = json!(state.to_string());
        }
    }
    snap
}
fn compare(sql: &mut Conn, expected: &Value, tag: &str) {
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    let roles: Vec<Value> = roles
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let accounts: Vec<Value> = accounts
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    for (got, exp) in roles.iter().zip(expected["Characters"].as_array().unwrap()) {
        let got = row(got);
        let exp = row(exp);
        assert_eq!(
            got.state().unwrap(),
            exp.state().unwrap(),
            "{tag}: character state values {} ",
            got.id
        );
        assert_eq!(got, exp, "{tag}: entire raw character StateJson {}", got.id);
    }
    assert_eq!(
        roles.len(),
        expected["Characters"].as_array().unwrap().len()
    );
    assert!(
        json!(accounts) == expected["Accounts"],
        "{tag}: accounts differ"
    );
    let (rev, raw): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(
        rev,
        expected["Revision"].as_i64().unwrap(),
        "{tag}: world revision"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap(),
        expected["Globals"],
        "{tag}: globals"
    );
    assert_eq!(
        raw,
        expected["Globals"].to_string(),
        "{tag}: globals raw insertion order"
    );
}

#[test]
#[ignore = "actual source pet feed and native TCP, isolated MySQL; Actions only"]
fn actual_csharp_pet_feed_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("PET_FEED_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_PET_FEED_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_pet_feed_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("CN100_DB_USER").unwrap();
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &db_user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db))
            .user(Some(db_user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    let now = source["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let (mut socket, mut seq, initial_selection) = join(
        addr,
        store.clone(),
        pending.clone(),
        "aabbccddee61",
        now,
        0,
        &mut sql,
        &source["RosterDenied"],
    );
    let steps = source["Steps"].as_array().unwrap();
    let selections = source["Selections"].as_array().unwrap();
    assert_eq!(steps.len(), 14);
    assert_eq!(selections.len(), 7);
    let mut commits = 0;
    let mut selection = 0usize;
    let mut current = 0u8;
    let mut deadlines = BTreeMap::<u16, i64>::new();
    let mut entered_dungeon = false;
    let compare_selection = |value: &Value, frames: Vec<Vec<u8>>| {
        let actual = frames
            .iter()
            .filter(|f| f[..3] == [0, 105, 0] || f[..3] == [0, 13, 0] && matches!(f[16], 3 | 7))
            .collect::<Vec<_>>();
        let expected = value["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "pet selection count");
        for (a, e) in actual.iter().zip(expected) {
            let e = decode(e);
            assert_eq!(&a[..7], &e[..7]);
            assert_eq!(&a[13..], &e[13..]);
        }
    };
    compare_selection(&selections[0], initial_selection);
    compare(&mut sql, &selections[0]["After"], "selection 0");
    selection += 1;
    for step in steps {
        let name = step["Name"].as_str().unwrap();
        let role = step["Role"].as_u64().unwrap() as u8;
        if role != current {
            clock.0.store(
                selections[selection]["Now"].as_u64().unwrap(),
                Ordering::Release,
            );
            request(&mut socket, &mut seq, 7, &[]);
            barrier(&mut socket, &mut seq);
            request(&mut socket, &mut seq, 4, &[role, 0]);
            compare_selection(&selections[selection], barrier(&mut socket, &mut seq));
            compare(
                &mut sql,
                &normalized(&selections[selection]["After"], &deadlines),
                "profession selection",
            );
            assert_eq!(selections[selection]["Index"], role);
            selection += 1;
            current = role;
        }
        if step["Dungeon"].as_bool().unwrap() && !entered_dungeon {
            let setup = &source["DungeonSetup"];
            compare(
                &mut sql,
                &normalized(&setup["Before"], &deadlines),
                "before original ordinary dungeon entry",
            );
            for command in setup["Commands"].as_array().unwrap() {
                clock
                    .0
                    .store(command["Now"].as_u64().unwrap(), Ordering::Release);
                let op = command["Opcode"].as_u64().unwrap() as u16;
                request(&mut socket, &mut seq, op, &decode(&command["Body"]));
                let actual = barrier(&mut socket, &mut seq);
                if op == 16 {
                    assert!(
                        actual.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1),
                        "native actual ordinary C16 rejected"
                    );
                    let want = command["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode)
                        .find(|f| f[..3] == [1, 16, 0] && f[16] == 1)
                        .unwrap();
                    let got = actual
                        .iter()
                        .find(|f| f[..3] == [1, 16, 0] && f[16] == 1)
                        .unwrap();
                    assert_eq!(&got[13..], &want[13..]);
                }
            }
            entered_dungeon = true;
            compare(
                &mut sql,
                &normalized(&setup["After"], &deadlines),
                "after original ordinary dungeon entry",
            );
            clock
                .0
                .store(step["Now"].as_u64().unwrap(), Ordering::Release);
        }
        clock
            .0
            .store(step["Now"].as_u64().unwrap(), Ordering::Release);
        compare(
            &mut sql,
            &normalized(&step["Before"], &deadlines),
            &format!("{name} before"),
        );
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER pet_feed_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pet feed failure'").unwrap();
        }
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        let actual = barrier(&mut socket, &mut seq);
        if fault {
            sql.query_drop("DROP TRIGGER pet_feed_fault").unwrap();
        }
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{name}: frame count");
        for (got, want) in actual.iter().zip(expected) {
            let want = decode(want);
            assert_eq!(&got[..7], &want[..7], "{name}: header");
            assert_eq!(&got[13..], &want[13..], "{name}: body");
        }
        if step["Saved"].as_bool().unwrap() {
            let start = step["Now"].as_i64().unwrap();
            let end = step["AfterTime"].as_i64().unwrap();
            let source_deadline = step["Deadline"].as_i64().unwrap();
            assert!((start + 10000..=end + 10000).contains(&source_deadline));
            let selected = step["After"]["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["Slot"] == role)
                .unwrap();
            deadlines.insert(selected["Id"].as_u64().unwrap() as u16, start + 10000);
            commits += 1;
        }
        compare(&mut sql, &normalized(&step["After"], &deadlines), name);
    }
    assert_eq!(commits, 4);
    assert!(entered_dungeon);
    for value in &selections[selection..] {
        let role = value["Index"].as_u64().unwrap() as u8;
        request(&mut socket, &mut seq, 7, &[]);
        barrier(&mut socket, &mut seq);
        request(&mut socket, &mut seq, 4, &[role, 0]);
        compare_selection(value, barrier(&mut socket, &mut seq));
        compare(
            &mut sql,
            &normalized(&value["After"], &deadlines),
            "pet relog selection",
        );
    }
    compare(
        &mut sql,
        &normalized(&source["Final"], &deadlines),
        "pet final",
    );
    drop(socket);
    game.stop();
    println!("NATIVE_PET_FEED_TCP_PASS steps=14 commits=4 selections=7 dungeon=3 roster=1");
}
