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
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"expert_production_owner","password":"economy-test-only","mac":mac})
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
    let selected = barrier(&mut stream, &mut seq);
    assert!(selected.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
    (stream, seq, selected)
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
fn normalized_snapshot(expected: &Value, random_exp: Option<i64>) -> Value {
    let mut snapshot = expected.clone();
    if let Some(exp) = random_exp {
        for role in snapshot["Characters"].as_array_mut().unwrap() {
            if role["Slot"].as_i64() == Some(5) {
                let mut state: Value =
                    serde_json::from_str(role["StateJson"].as_str().unwrap()).unwrap();
                state["expert_job"]["exp"] = json!(exp);
                role["StateJson"] = json!(state.to_string());
            }
        }
    }
    snapshot
}
fn compare_variable_exp_frame(got: &[u8], want: &[u8]) -> Option<i64> {
    if got[..3] == [1, 238, 0] {
        assert_eq!(got.len(), want.len());
        assert_eq!(&got[..7], &want[..7]);
        assert_eq!(&got[13..got.len() - 1], &want[13..want.len() - 1]);
        let actual = i64::from(*got.last().unwrap());
        let source = i64::from(*want.last().unwrap());
        assert!((1..=2).contains(&actual) && (1..=2).contains(&source));
        return Some(actual);
    }
    if got[..3] == [0, 2, 0] && got[16] == 0 {
        assert_eq!(got.len(), want.len());
        assert_eq!(&got[..7], &want[..7]);
        let offset =
            16 + 578 + u32::from_le_bytes(got[16 + 147..16 + 151].try_into().unwrap()) as usize - 4;
        assert_eq!(&got[13..offset], &want[13..offset]);
        assert_eq!(&got[offset + 4..], &want[offset + 4..]);
        let actual = i64::from(i32::from_le_bytes(
            got[offset..offset + 4].try_into().unwrap(),
        ));
        let source = i64::from(i32::from_le_bytes(
            want[offset..offset + 4].try_into().unwrap(),
        ));
        assert!((1..=2).contains(&actual) && (1..=2).contains(&source));
        return Some(actual);
    }
    assert_eq!(&got[..7], &want[..7]);
    assert_eq!(&got[13..], &want[13..]);
    None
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
#[ignore = "actual source expert production and native TCP, isolated MySQL; Actions only"]
fn actual_csharp_expert_production_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("EXPERT_PRODUCTION_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let metadata = crate::expert_production::product_metadata().unwrap();
    let expected = source["Products"].as_object().unwrap();
    assert_eq!(expected.len(), 131);
    for (id, rule) in expected {
        assert_eq!(&metadata["Products"][id], rule, "product rule {id}");
    }
    let db = std::env::var("RUST_EXPERT_PRODUCTION_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_expert_production_rust_")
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
    let (mut socket, mut seq, initial_selection) =
        join(addr, store.clone(), pending.clone(), "aabbccddee61", now, 0);
    let steps = source["Steps"].as_array().unwrap();
    let selections = source["Selections"].as_array().unwrap();
    assert_eq!(steps.len(), 17);
    assert_eq!(selections.len(), 11);
    let mut commits = 0;
    let mut selection = 0usize;
    let mut random_exp = None;
    let mut current = 0u8;
    let compare_selection = |value: &Value, frames: Vec<Vec<u8>>| {
        let actual = frames
            .iter()
            .filter(|f| {
                f[..3] == [0, 205, 0] || f[..3] == [0, 13, 0] && f.len() > 172 && f[16] == 0
            })
            .collect::<Vec<_>>();
        let expected = value["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "N205 selection count");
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
            request(&mut socket, &mut seq, 7, &[]);
            barrier(&mut socket, &mut seq);
            request(&mut socket, &mut seq, 4, &[role, 0]);
            compare_selection(&selections[selection], barrier(&mut socket, &mut seq));
            compare(
                &mut sql,
                &normalized_snapshot(&selections[selection]["After"], random_exp),
                "profession selection",
            );
            assert_eq!(selections[selection]["Index"], role);
            selection += 1;
            current = role;
        }
        compare(
            &mut sql,
            &normalized_snapshot(&step["Before"], random_exp),
            &format!("{name} before"),
        );
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER expert_production_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated expert production failure'").unwrap();
        }
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        let actual = barrier(&mut socket, &mut seq);
        if fault {
            sql.query_drop("DROP TRIGGER expert_production_fault")
                .unwrap();
        }
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{name}: frame count");
        if step["Random"].as_bool().unwrap() {
            let mut observed = None;
            for (got, want) in actual.iter().zip(expected) {
                let want = decode(want);
                if let Some(value) = compare_variable_exp_frame(got, &want) {
                    assert!(
                        observed.is_none_or(|prior| prior == value),
                        "random ACK and scene exp differ"
                    );
                    observed = Some(value);
                }
            }
            random_exp = Some(observed.expect("actual RNG evidence"));
        } else {
            for (got, want) in actual.iter().zip(expected) {
                let want = decode(want);
                assert_eq!(&got[..7], &want[..7], "{name}: header");
                assert_eq!(&got[13..], &want[13..], "{name}: body");
            }
        }
        compare(
            &mut sql,
            &normalized_snapshot(&step["After"], random_exp),
            name,
        );
        commits += usize::from(step["Saved"].as_bool().unwrap());
    }
    assert_eq!(commits, 6);
    for value in &selections[selection..] {
        let role = value["Index"].as_u64().unwrap() as u8;
        request(&mut socket, &mut seq, 7, &[]);
        barrier(&mut socket, &mut seq);
        request(&mut socket, &mut seq, 4, &[role, 0]);
        compare_selection(value, barrier(&mut socket, &mut seq));
        compare(
            &mut sql,
            &normalized_snapshot(&value["After"], random_exp),
            "expert relog selection",
        );
    }
    compare(
        &mut sql,
        &normalized_snapshot(&source["Final"], random_exp),
        "expert final",
    );
    drop(socket);
    game.stop();
    println!("NATIVE_EXPERT_PRODUCTION_TCP_PASS steps=17 commits=6 selections=11 products=131");
}
