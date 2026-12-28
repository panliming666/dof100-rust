use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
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
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    let owner = std::env::var("AVATAR_EXPANSION_ORDINARY_TEST_OWNER").unwrap();
    let game_password = std::env::var("AVATAR_EXPANSION_ORDINARY_TEST_PASSWORD").unwrap();
    assert!(
        owner
            .strip_prefix("axo_")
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
    (stream, seq)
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
    assert_eq!(json!(accounts), expected["Accounts"], "{tag}: accounts");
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

fn avatar_frame(frames: &[Vec<u8>]) -> Option<&Vec<u8>> {
    frames
        .iter()
        .find(|f| f.len() >= 21 && f[..3] == [0, 13, 0] && f[16] == 1)
}
#[test]
#[ignore = "actual pinned C# old avatar coupon consumption + native TCP, isolated MySQL only"]
fn actual_csharp_avatar_expansion_ordinary_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("AVATAR_EXPANSION_ORDINARY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let expected = (1..=15)
        .map(|stage| json!([2683900 + stage, stage, 1980, i32::MAX]))
        .collect::<Vec<_>>();
    assert_eq!(source["Metadata"], json!(expected));
    let db = std::env::var("RUST_AVATAR_EXPANSION_ORDINARY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_avatar_expansion_ordinary_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("CN100_DB_USER").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &user,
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
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    let now = source["Now"].as_u64().unwrap() * 1000;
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
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut socket, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee61", now);
    let mut redeems = 0;
    let mut commits = 0;
    let mut final_avatar = None;
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("avatar expansion stage: {name}");
        let op = step["Opcode"].as_u64().unwrap() as u16;
        let saved = step["Saved"].as_bool();
        let movement = step["Movement"].as_bool().unwrap();
        if saved.is_some() || movement {
            compare(&mut sql, &step["Before"], name);
        }
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER ordinary_avatar_expand_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated old avatar expansion failure'").unwrap();
        }
        request(&mut socket, &mut seq, op, &decode(&step["Body"]));
        let frames = barrier(&mut socket, &mut seq);
        if fault {
            sql.query_drop("DROP TRIGGER ordinary_avatar_expand_fault")
                .unwrap();
        }
        let expected = step["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        if saved.is_some() || movement {
            assert_eq!(
                frames.len(),
                expected.len(),
                "{name}: actual source frame count"
            );
            for (actual, source) in frames.iter().zip(&expected) {
                assert_eq!(&actual[..7], &source[..7], "{name}: message");
                assert_eq!(
                    &actual[13..],
                    &source[13..],
                    "{name}: source exact message body"
                );
            }
            if movement && op == 35 {
                assert!(
                    frames.iter().any(|v| v[..3] == [0, 23, 0]),
                    "actual ordinary town exit"
                );
            }
            if saved == Some(true) {
                commits += 1;
                if op == 44 {
                    redeems += 1;
                }
            }
            compare(&mut sql, &step["After"], name);
        } else if op == 4 {
            assert!(
                frames.iter().any(|v| v[..3] == [1, 4, 0] && v[16] == 1),
                "{name}: actual source select"
            );
            if let Some(source_avatar) = avatar_frame(&expected) {
                let got = avatar_frame(&frames).expect("actual avatar snapshot");
                assert_eq!(
                    &got[16..],
                    &source_avatar[16..],
                    "{name}: actual source capacity and existing avatars"
                );
                if name == "reselect-main" {
                    assert_eq!(u16::from_le_bytes([got[17], got[18]]), 120);
                    final_avatar = Some(source_avatar.clone());
                }
            }
        }
    }
    assert_eq!((redeems, commits), (15, 17));
    assert_eq!(source["Redeems"], redeems);
    assert_eq!(source["Commits"], commits);
    compare(&mut sql, &source["Final"], "after original reselect");
    drop(socket);
    let (mut rejoin, mut sequence) = join(addr, store, pending, "aabbccddee62", now);
    request(&mut rejoin, &mut sequence, 4, &[0, 0]);
    let frames = barrier(&mut rejoin, &mut sequence);
    assert!(frames.iter().any(|v| v[..3] == [1, 4, 0] && v[16] == 1));
    let actual = avatar_frame(&frames).expect("actual rejoin avatar snapshot");
    assert_eq!(
        &actual[16..],
        &final_avatar.expect("source reselect evidence")[16..]
    );
    assert_eq!(u16::from_le_bytes([actual[17], actual[18]]), 120);
    compare(&mut sql, &source["Final"], "after fresh native rejoin");
    drop(rejoin);
    game.stop();
    println!("NATIVE_AVATAR_EXPANSION_ORDINARY_TCP_PASS redeems=15 commits=17 slots=120");
}
