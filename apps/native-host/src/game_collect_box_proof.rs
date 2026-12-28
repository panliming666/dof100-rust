use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::{Read, Write};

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
    index: u8,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"collect_box_owner","password":"economy-test-only","mac":mac})
            )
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
    request(&mut stream, &mut seq, 4, &[index, 0]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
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

#[test]
#[ignore = "actual source collection commands and native TCP, isolated MySQL; Actions only"]
fn actual_csharp_collect_box_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("COLLECT_BOX_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_COLLECT_BOX_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_collect_box_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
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
            .user(Some("cn100_audit"))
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
    let (mut socket, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee61", now, 0);
    request(&mut socket, &mut seq, 63, &[]);
    barrier(&mut socket, &mut seq);
    let steps = source["Steps"].as_array().unwrap();
    assert_eq!(steps.len(), 19);
    let mut commits = 0;
    fn exact(actual: &[Vec<u8>], expected: &Value, name: &str) {
        let expected = expected.as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{name}: frame count");
        for (got, want) in actual.iter().zip(expected) {
            let want = decode(want);
            assert_eq!(&got[..7], &want[..7], "{name}: frame header");
            assert_eq!(&got[13..], &want[13..], "{name}: packet body");
        }
    }
    for step in steps {
        let name = step["Name"].as_str().unwrap();
        compare(&mut sql, &step["Before"], &format!("{name} before"));
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER box_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated box failure'").unwrap();
        }
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        let actual = barrier(&mut socket, &mut seq);
        if fault {
            sql.query_drop("DROP TRIGGER box_fault").unwrap();
        }
        exact(&actual, &step["Frames"], name);
        compare(&mut sql, &step["After"], name);
        commits += usize::from(step["Saved"].as_bool().unwrap());
    }
    assert_eq!(commits, 10);
    for (index, target) in [(0, "Relog"), (1, "Sibling")] {
        request(&mut socket, &mut seq, 7, &[]);
        barrier(&mut socket, &mut seq);
        request(&mut socket, &mut seq, 4, &[index, 0]);
        let entry = barrier(&mut socket, &mut seq);
        assert!(entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
        request(&mut socket, &mut seq, 63, &[]);
        let ready = barrier(&mut socket, &mut seq);
        let boxes = ready
            .into_iter()
            .filter(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 1018)
            .collect::<Vec<_>>();
        exact(&boxes, &source[target], target);
    }
    compare(&mut sql, &source["Final"], "after role relog and sibling");
    drop(socket);
    game.stop();
    println!("NATIVE_COLLECT_BOX_TCP_PASS steps=19 commits=10 relog=12 sibling=12");
}

fn join_shared_owner(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &str,
    password: &str,
    mac: &str,
    now: u64,
) -> (TcpStream, u16) {
    // Same already verified normal login/roster path; identities are solely
    // provided by this isolated test run, not source or production constants.
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap(),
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

fn shared_box_compare(sql: &mut Conn, expected: &Value) {
    // Assertions report only fixed stages, not role or account payloads.
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    let wanted = expected["Characters"].as_array().unwrap();
    assert!(roles.len() == wanted.len(), "shared role count");
    for (got, want) in roles.iter().zip(wanted) {
        let observed: CharacterRecord = serde_json::from_str(got).unwrap();
        assert!(observed == row(want), "shared raw physical role equality");
    }
    let actual: Vec<Value> = accounts
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    assert!(
        json!(actual) == expected["Accounts"],
        "shared account isolation"
    );
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(
        rev,
        expected["Revision"].as_i64().unwrap(),
        "shared source revision"
    );
    assert!(
        globals == expected["Globals"].to_string(),
        "shared raw globals"
    );
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let docs = docs.into_iter().map(|(key,rev,payload)|json!({"Key":key,"Revision":rev,"Payload":serde_json::from_str::<Value>(&payload).unwrap()})).collect::<Vec<_>>();
    assert!(
        json!(docs) == expected["Documents"],
        "shared document equality"
    );
}

#[test]
#[ignore = "isolated actual shared collection withdrawal source and native TCP, dedicated Actions DB only"]
fn actual_csharp_collect_shared_withdrawal_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("COLLECT_SHARED_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_COLLECT_SHARED_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_collect_shared_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let db_user = std::env::var("CN100_DB_USER").unwrap();
    let db_secret = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("COLLECT_SHARED_OWNER").unwrap();
    let other = std::env::var("COLLECT_SHARED_OTHER").unwrap();
    let owner_secret = std::env::var("COLLECT_SHARED_OWNER_SECRET").unwrap();
    let other_secret = std::env::var("COLLECT_SHARED_OTHER_SECRET").unwrap();
    let owner_mac = std::env::var("COLLECT_SHARED_OWNER_MAC").unwrap();
    let other_mac = std::env::var("COLLECT_SHARED_OTHER_MAC").unwrap();
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    assert!(db_user.strip_prefix("audit_").is_some_and(|v| hex(v, 12)));
    assert!(hex(&db_secret, 48));
    for id in [&owner, &other] {
        assert!(id.strip_prefix("cbx_").is_some_and(|v| hex(v, 12)));
    }
    assert!(owner != other && owner_secret != other_secret && owner_mac != other_mac);
    for s in [&owner_secret, &other_secret] {
        assert!(hex(s, 48));
    }
    for s in [&owner_mac, &other_mac] {
        assert!(hex(s, 12));
    }
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &db_user,
                db_secret.clone(),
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
            .pass(Some(db_secret)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    for doc in source["Initial"]["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",
            params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Payload"].to_string()}).unwrap();
    }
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
    let mut owner_peer = None;
    let mut other_peer = None;
    let steps = source["Steps"].as_array().unwrap();
    assert_eq!(steps.len(), 19);
    let mut commits = 0;
    let mut actions = 0;
    let mut views = 0;
    let mut rollbacks = 0;
    let account_rows = source["Initial"]["Characters"].as_array().unwrap();
    let role_a = account_rows
        .iter()
        .map(row)
        .find(|r| r.account_id == owner && r.slot == 0)
        .unwrap()
        .id;
    let role_b = account_rows
        .iter()
        .map(row)
        .find(|r| r.account_id == owner && r.slot == 1)
        .unwrap()
        .id;
    let role_c = account_rows
        .iter()
        .map(row)
        .find(|r| r.account_id == other && r.slot == 0)
        .unwrap()
        .id;
    let held = |sql: &mut Conn, id: u16| {
        let raw: String = sql
            .exec_first(
                "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
                params! {"id"=>id},
            )
            .unwrap()
            .unwrap();
        let record: CharacterRecord = serde_json::from_str(&raw).unwrap();
        let state = record.state().unwrap();
        state
            .get("inventory")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| v[1].as_i64() == Some(490708048))
            .map(|v| v[2].as_i64().unwrap())
            .sum::<i64>()
    };
    let shared = |sql: &mut Conn, account: &str| {
        let raw: String = sql
            .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        let globals: Value = serde_json::from_str(&raw).unwrap();
        globals["SharedCollectBoxes"][account]
            .as_array()
            .map_or(0, |v| {
                v.iter().filter(|i| i.as_i64() == Some(490708048)).count()
            }) as i64
    };
    fn exact_shared(actual: &[Vec<u8>], expected: &Value) {
        let expected = expected.as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "shared source response count");
        for (got, want) in actual.iter().zip(expected) {
            let want = decode(want);
            assert!(
                got[..7] == want[..7] && got[13..] == want[13..],
                "shared exact original response"
            );
        }
    }
    sql.query_drop("CREATE TABLE collect_shared_attempts(marker INT NOT NULL) ENGINE=MyISAM")
        .unwrap();
    for step in steps {
        let name = step["Name"].as_str().unwrap();
        // Fixed source-authored test labels only. No payloads or credentials.
        assert!(name.len() < 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
        eprintln!("shared collection stage: {name}");
        let is_other = step["Other"].as_bool().unwrap();
        let peer = if is_other {
            &mut other_peer
        } else {
            &mut owner_peer
        };
        let kind = step["Kind"].as_str().unwrap();
        shared_box_compare(&mut sql, &step["Before"]);
        if peer.is_none() {
            assert_eq!(kind, "select");
            *peer = Some(join_shared_owner(
                addr,
                store.clone(),
                pending.clone(),
                if is_other { &other } else { &owner },
                if is_other {
                    &other_secret
                } else {
                    &owner_secret
                },
                if is_other { &other_mac } else { &owner_mac },
                now,
            ));
        }
        let (socket, seq) = peer.as_mut().unwrap();
        match kind {
            "select" => {
                let index = step["Index"].as_u64().unwrap() as u8;
                request(socket, seq, 4, &[index, 0]);
                let entry = barrier(socket, seq);
                let ack = entry
                    .iter()
                    .filter(|f| f[..3] == [1, 4, 0])
                    .collect::<Vec<_>>();
                assert_eq!(ack.len(), 1);
                assert_eq!(ack[0][16], 1);
                assert_eq!(
                    u16::from_le_bytes(ack[0][25..27].try_into().unwrap()),
                    step["Role"].as_u64().unwrap() as u16
                );
                request(socket, seq, 63, &[]);
                let boxes = barrier(socket, seq)
                    .into_iter()
                    .filter(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 1018)
                    .collect::<Vec<_>>();
                exact_shared(&boxes, &step["Frames"]);
                assert_eq!(boxes.len(), 12);
                views += 1;
            }
            "leave" => {
                request(socket, seq, 7, &[]);
                barrier(socket, seq);
            }
            "action" => {
                let fault = step["SqlFault"].as_bool().unwrap();
                if fault {
                    sql.query_drop("CREATE TRIGGER box_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO collect_shared_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated shared box write failure'; END").unwrap();
                }
                request(
                    socket,
                    seq,
                    step["Opcode"].as_u64().unwrap() as u16,
                    &decode(&step["Body"]),
                );
                let actual = barrier(socket, seq);
                if fault {
                    sql.query_drop("DROP TRIGGER box_fault").unwrap();
                    let attempts: u64 = sql
                        .query_first("SELECT COUNT(*) FROM collect_shared_attempts")
                        .unwrap()
                        .unwrap();
                    assert_eq!(attempts, 1, "actual shared rollback attempt");
                    rollbacks += 1;
                }
                exact_shared(&actual, &step["Frames"]);
                commits += usize::from(step["Saved"].as_bool().unwrap());
                actions += 1;
            }
            _ => panic!("unexpected shared stage"),
        }
        shared_box_compare(&mut sql, &step["After"]);
        assert_eq!(
            held(&mut sql, role_a) + held(&mut sql, role_b) + shared(&mut sql, &owner),
            1
        );
        assert_eq!((held(&mut sql, role_c), shared(&mut sql, &other)), (0, 0));
    }
    assert_eq!((actions, commits, views, rollbacks), (10, 5, 5, 1));
    assert_eq!(
        (
            held(&mut sql, role_a),
            held(&mut sql, role_b),
            shared(&mut sql, &owner)
        ),
        (0, 1, 0)
    );
    shared_box_compare(&mut sql, &source["Final"]);
    sql.query_drop("DROP TABLE collect_shared_attempts")
        .unwrap();
    drop(owner_peer);
    drop(other_peer);
    game.stop();
    println!("NATIVE_COLLECT_SHARED_PASS actions=10 commits=5 views=5 rollback=1 original=1");
}
