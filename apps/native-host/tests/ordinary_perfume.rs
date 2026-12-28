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
    time::{Duration, Instant},
};

struct Clock(u64, Instant);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0 + self.1.elapsed().as_millis() as u64)
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.1.elapsed().as_millis() as i64)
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
    println!("PERFUME_CASE {label}");
    let mut cases = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["Name"] == label);
    let case = cases.next().unwrap();
    assert!(cases.next().is_none());
    if case["Wait"] == true {
        std::thread::sleep(Duration::from_millis(1700));
    }
    let before = snapshot(sql);
    let body = decode(&case["Body"]);
    let actual = command(stream, seq, 44, &body);
    let expected = case["Frames"].as_array().unwrap();
    let first = actual
        .first()
        .map(|f| {
            format!(
                "{}/{}",
                f[0],
                u16::from_le_bytes(f[1..3].try_into().unwrap())
            )
        })
        .unwrap_or_else(|| "none".into());
    let success = actual.first().is_some_and(|f| f.get(16) == Some(&1));
    println!(
        "PERFUME_RESPONSE actual={} expected={} first={} success={}",
        actual.len(),
        expected.len(),
        first,
        success
    );
    assert_eq!(actual.len(), expected.len(), "actual C44 response count");
    for (got, exp) in actual.iter().zip(expected) {
        let exp = decode(exp);
        assert_eq!(&got[..7], &exp[..7], "original frame header");
        assert_eq!(&got[13..], &exp[13..], "original frame payload");
    }
    assert_eq!(snapshot(sql), before, "C44 must not write any physical row");
    assert_eq!(actual.len(), if case["Success"] == true { 2 } else { 1 });
    actual.len()
}

fn held(sql: &mut Conn, role_id: u16, owner: &str) -> i64 {
    let raw_globals: String = sql
        .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let globals: Value = serde_json::from_str(&raw_globals).unwrap();
    let pool = &globals["AccountFixedMaterials"][owner];
    assert!(
        pool["Version"] == 1
            && pool["Revision"] == 0
            && pool["Counts"].as_array().is_some_and(
                |counts| counts.len() == 12 && counts.iter().all(|v| v.as_i64() == Some(0))
            )
            && globals
                .get("AccountFixedMaterialBlocks")
                .is_none_or(|value| value.is_null()
                    || value
                        .as_object()
                        .is_some_and(|map| !map.contains_key(owner))),
        "actual initialized zero view required"
    );
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>role_id},
        )
        .unwrap()
        .unwrap();
    let role: CharacterRecord = serde_json::from_str(&raw).unwrap();
    assert_eq!(role.account_id, owner);
    assert_eq!(role.level, 10);
    let state = role.state().unwrap();
    let mut records = state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == 10162711)
        .map(|r| (r[0].as_i64().unwrap(), r[2].as_i64().unwrap()))
        .collect::<Vec<_>>();
    records.sort_unstable();
    assert_eq!(records, [(65, 2), (66, 1), (67, 1)]);
    state["fatigue"].as_i64().unwrap()
}

#[test]
#[ignore = "isolated existing ordinary synthetic owner, actual source and native paid entry/use; Actions only"]
fn actual_source_ordinary_perfume_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORDINARY_PERFUME_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Cases"].as_array().unwrap().len(), 12);
    let db = std::env::var("RUST_ORDINARY_PERFUME_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_perfume_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("RUST_ORDINARY_PERFUME_SQL_USER").unwrap();
    let expected_owner = std::env::var("RUST_ORDINARY_PERFUME_ACCOUNT").unwrap();
    let owner_secret = std::env::var("RUST_ORDINARY_PERFUME_PASSWORD").unwrap();
    let mac = std::env::var("RUST_ORDINARY_PERFUME_OWNER_MAC").unwrap();
    let hex = |value: &str, length| {
        value.len() == length
            && value
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    };
    assert!(
        db_user
            .strip_prefix("cn100_audit_")
            .is_some_and(|id| hex(id, 12))
    );
    assert!(
        expected_owner
            .strip_prefix("perfume_")
            .is_some_and(|id| hex(id, 8))
    );
    assert!(hex(&password, 48) && hex(&owner_secret, 48) && hex(&mac, 12));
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
    let initial = &source["Initial"];
    let accounts = initial["Accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1);
    let account: AccountRecord = serde_json::from_value(accounts[0].clone()).unwrap();
    assert_eq!(account.id, expected_owner);
    assert_eq!(source["Owner"], expected_owner);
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
        Arc::new(Clock(now, Instant::now())),
    )
    .unwrap();
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":&account.id,"password":owner_secret,"mac":&mac}))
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

    let mut total = 0;
    let mut cases_seen = 0;
    macro_rules! observed {
        ($name:literal) => {{
            held(&mut sql, role.id, &expected_owner);
            total += compare(&mut stream, &mut seq, &mut sql, &source, $name);
            held(&mut sql, role.id, &expected_owner);
            cases_seen += 1;
        }};
    }
    assert!(
        command(&mut stream, &mut seq, 4, &[0, 0])
            .iter()
            .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
    );
    command(&mut stream, &mut seq, 1715, &[]);
    observed!("town-denied");
    for (op, body) in [
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        command(&mut stream, &mut seq, op, body);
    }
    macro_rules! enter {
        () => {{
            let before = held(&mut sql, role.id, &expected_owner);
            assert!(
                command(&mut stream, &mut seq, 16, &[3, 0, 0, 0, 0])
                    .iter()
                    .any(|f| f[..3] == [1, 16, 0] && f[16] == 1)
            );
            assert_eq!(held(&mut sql, role.id, &expected_owner), before - 1);
        }};
    }
    macro_rules! start {
        () => {
            assert!(
                command(&mut stream, &mut seq, 37, &[])
                    .iter()
                    .any(|f| f[..3] == [1, 37, 0] && f[16] == 1)
            );
        };
    }
    macro_rules! leave {
        () => {
            assert!(
                command(&mut stream, &mut seq, 42, &[])
                    .iter()
                    .any(|f| f[..3] == [1, 42, 0] && f[16] == 1)
            );
        };
    }
    enter!();
    observed!("select-denied");
    start!();
    observed!("active-first");
    observed!("same-item-other-slot-cooldown");
    observed!("active-after-cooldown");
    observed!("same-item-first-slot-cooldown");
    observed!("locked-after-cooldown");
    observed!("empty-slot-denied");
    observed!("active-after-denied");
    leave!();
    observed!("returned-town-denied");
    enter!();
    start!();
    observed!("new-entry-active");
    leave!();
    assert!(
        command(&mut stream, &mut seq, 7, &[])
            .iter()
            .any(|f| f[..3] == [1, 7, 0] && f[16] == 1)
    );
    assert!(
        command(&mut stream, &mut seq, 4, &[0, 0])
            .iter()
            .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
    );
    command(&mut stream, &mut seq, 1715, &[]);
    observed!("reselected-town-denied");
    assert_eq!(cases_seen, 12);
    assert_eq!(total, 16);
    drop(stream);
    host.stop();
    println!("NATIVE_ORDINARY_PERFUME_PASS cases=12 uses=4 consumed=0 entries=2 frames=16");
}
