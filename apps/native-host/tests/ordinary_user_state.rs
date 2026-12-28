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
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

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
fn command(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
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
fn snapshot(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|query| sql.query(query).unwrap()).collect()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn compare(
    stream: &mut TcpStream,
    seq: &mut u16,
    sql: &mut Conn,
    source: &Value,
    label: &str,
) -> usize {
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["Label"] == label)
        .collect();
    assert_eq!(cases.len(), 6);
    let before = snapshot(sql);
    let mut frames = 0;
    for case in cases {
        let body = decode(&case["Body"]);
        let actual = command(stream, seq, 191, &body);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{label} C191 response count");
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{label} original frame header");
            assert_eq!(&got[13..], &exp[13..], "{label} original frame payload");
            assert_eq!(got[0], 0);
        }
        assert_eq!(
            snapshot(sql),
            before,
            "{label} ordinary C191 must not write any physical row"
        );
        frames += actual.len();
    }
    frames
}

#[test]
#[ignore = "isolated original ordinary own-state display and native TCP/SQL; Actions only"]
fn actual_csharp_ordinary_user_state_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORDINARY_STATE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Cases"].as_array().unwrap().len(), 36);
    let db = std::env::var("RUST_ORDINARY_STATE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_ordinary_state_rust_")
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
    let initial = &source["Initial"];
    let accounts = initial["Accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1);
    let account: AccountRecord = serde_json::from_value(accounts[0].clone()).unwrap();
    assert_eq!(account.id, "ordinary_state_owner");
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>accounts[0].to_string()},
    )
    .unwrap();
    let roles = initial["Characters"].as_array().unwrap();
    assert_eq!(roles.len(), 1);
    let role: CharacterRecord = serde_json::from_value(roles[0].clone()).unwrap();
    assert_eq!(
        i32::from(role.id),
        source["RoleId"].as_i64().unwrap() as i32
    );
    assert_eq!(role.account_id, account.id);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"row"=>serde_json::to_string(&role).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    let now = source["Now"].as_u64().unwrap();
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let host = NativeGameServer::start_with_clock(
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
    let auth = AuthService::new(store, pending);
    let mac = "aabbccddee71";
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":&account.id,"password":"state-test-only","mac":mac})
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
    command(&mut stream, &mut seq, 8, &[]);
    let mut total = compare(&mut stream, &mut seq, &mut sql, &source, "Roster");
    assert!(
        command(&mut stream, &mut seq, 4, &[0, 0])
            .iter()
            .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
    );
    command(&mut stream, &mut seq, 1715, &[]);
    total += compare(&mut stream, &mut seq, &mut sql, &source, "Town");
    for (op, body) in [
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        command(&mut stream, &mut seq, op, body);
    }
    assert!(
        command(&mut stream, &mut seq, 16, &[3, 0, 0, 0, 0])
            .iter()
            .any(|f| f[..3] == [1, 16, 0] && f[16] == 1)
    );
    total += compare(&mut stream, &mut seq, &mut sql, &source, "DungeonSelect");
    assert!(
        command(&mut stream, &mut seq, 37, &[])
            .iter()
            .any(|f| f[..3] == [1, 37, 0] && f[16] == 1)
    );
    total += compare(&mut stream, &mut seq, &mut sql, &source, "Dungeon");
    assert!(
        command(&mut stream, &mut seq, 42, &[])
            .iter()
            .any(|f| f[..3] == [1, 42, 0] && f[16] == 1)
    );
    total += compare(&mut stream, &mut seq, &mut sql, &source, "Returned");
    assert!(
        command(&mut stream, &mut seq, 7, &[])
            .iter()
            .any(|f| f[..3] == [1, 7, 0] && f[16] == 1)
    );
    total += compare(&mut stream, &mut seq, &mut sql, &source, "Deselected");
    assert_eq!(total, 24);
    drop(stream);
    host.stop();
    println!(
        "NATIVE_ORDINARY_USER_STATE_PASS cases=36 frames=24 phases=6 actual-C4-C16-C37-C42-C7=true ordinary-read-only=true"
    );
}
