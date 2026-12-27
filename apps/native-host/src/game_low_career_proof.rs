use super::*;
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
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

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap()
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> CharacterRecord {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for doc in case["BeforeDocuments"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Raw"].as_str().unwrap()}).unwrap();
    }
    let character = row(&case["PhysicalBefore"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    let sibling = row(&case["Sibling"]);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,1,:row)",params!{"id"=>sibling.id,"owner"=>&sibling.account_id,"slot"=>sibling.slot,"name"=>&sibling.name,"row"=>serde_json::to_string(&sibling).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn documents(sql: &mut Conn) -> Value {
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Value::Array(docs.into_iter().map(|(key,revision,payload)|json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap(),"Raw":payload})).collect())
}
fn compare(packets: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        packets.len(),
        expected.len(),
        "{label} actual={:?} source={:?}",
        packets
            .iter()
            .map(|p| (p[0], opcode(p)))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|p| {
                let p = decode(p);
                (p[0], opcode(&p))
            })
            .collect::<Vec<_>>()
    );
    for (index, (p, e)) in packets.iter().zip(expected).enumerate() {
        let e = decode(e);
        let mut p = p.clone();
        assert_eq!(p[..3], e[..3], "{label} packet {index}");
        assert_eq!(&p[13..16], &e[13..16], "{label} reserved/compression");
        if p[15] == 1 {
            assert_eq!(p[0], 0);
            assert_eq!(&p[7..15], &e[7..15], "{label} original compressed header");
            let decompress = |frame: &[u8]| {
                let mut result = Vec::new();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut result)
                    .unwrap();
                result
            };
            assert_eq!(
                decompress(&p),
                decompress(&e),
                "{label} exact decompressed contents"
            );
            continue;
        }
        assert_eq!(
            dof100_wire::checksum(&p[11..]),
            u32::from_le_bytes(p[7..11].try_into().unwrap()),
            "{label} frame checksum"
        );
        assert_eq!(
            dof100_wire::checksum(&e[11..]),
            u32::from_le_bytes(e[7..11].try_into().unwrap()),
            "{label} source frame checksum"
        );
        if p[0] == 0 && opcode(&p) == 29 {
            for frame in [&p, &e] {
                assert_eq!(frame.len(), 39);
                assert!(u32::from_le_bytes(frame[19..23].try_into().unwrap()) < i32::MAX as u32);
            }
            p[19..23].copy_from_slice(&e[19..23]);
        }
        // Actual C4 fixture starts with a real login/roster transport while
        // source is an already authenticated connection. Only normalize the
        // transport sequence and independently verified checksum.
        assert_eq!(
            &p[13..16],
            &e[13..16],
            "{label} reserved/compression header"
        );
        p[11..13].copy_from_slice(&e[11..13]);
        let checksum = dof100_wire::checksum(&p[11..]);
        p[7..11].copy_from_slice(&checksum.to_le_bytes());
        assert_eq!(p, e, "{label} packet {index}");
    }
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
    // All source operations in the fixture share one civil-clock sample.
    // Socket silence probes must not create artificial activity duration.
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(1000)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}

fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &AccountRecord,
    mac: &str,
    now: u64,
    unselected: Option<&Value>,
    selector: u16,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":"lowcareer-test-only","mac":mac})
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
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    eprintln!("native branch fixture auth roster {mac}");
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    let roster = fence(&mut stream, &mut seq, false);
    assert!(roster.iter().any(|f| f[0] == 0 && opcode(f) == 2));
    if let Some(expected) = unselected {
        let body = (1..=13).map(|x| x * 7).chain([1, 1]).collect::<Vec<u8>>();
        let frames = command(&mut stream, &mut seq, 777, &body);
        compare(&frames, expected, "real unselected original C777");
    }
    request(&mut stream, &mut seq, 4, &selector.to_le_bytes());
    // A loaded source character sends the selection tail N1605/N1606/N1.
    // Do not mistake a temporary pause in C4 for a completed login.
    let mut selection = Vec::new();
    loop {
        let f = frame(&mut stream).expect("actual selection terminal N1605/N1606/N1");
        selection.push(f);
        if selection.len() >= 3
            && selection[selection.len() - 3..]
                .iter()
                .map(|f| (f[0], opcode(f)))
                .eq([(0, 1605), (0, 1606), (0, 1)])
        {
            break;
        }
        assert!(selection.len() < 1000);
    }
    selection.extend(fence(&mut stream, &mut seq, false));
    assert!(
        selection
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq, selection)
}

fn same_row(actual: &CharacterRecord, mut expected: CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "role source {label}"
    );
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, &expected, "physical role {label}");
}
fn last_body(frames: &[Vec<u8>], op: u16) -> Vec<u8> {
    frames
        .iter()
        .rev()
        .find(|f| f[0] == 0 && opcode(f) == op)
        .unwrap_or_else(|| panic!("missing real N{op}"))[16..]
        .to_vec()
}

fn command(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
    fence(stream, seq, false)
}
fn fence(stream: &mut TcpStream, seq: &mut u16, retired: bool) -> Vec<Vec<u8>> {
    // The next real serialized command gives a definite boundary even if
    // the preceding SQL stage takes longer than an arbitrary idle timeout.
    request(stream, seq, 637, &[255]);
    let mut frames = Vec::new();
    loop {
        let f = frame(stream).expect("real serialized C637 fence");
        if f[0] == 1 && opcode(&f) == 637 {
            assert_eq!(&f[16..], &[0, if retired { 20 } else { 1 }, 0]);
            break;
        }
        frames.push(f);
        assert!(frames.len() < 1000);
    }
    frames
}

fn physical(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    roles: (&CharacterRecord, &CharacterRecord),
    step: &Value,
    after: bool,
) {
    let snapshot = store.account_snapshot(&account.id).unwrap();
    let (role, sibling) = roles;
    let prefix = if after { "After" } else { "Before" };
    for (id, kind) in [(role.id, "Role"), (sibling.id, "Sibling")] {
        same_row(
            snapshot.characters.iter().find(|r| r.id == id).unwrap(),
            row(&step[format!("{prefix}{kind}")]),
            kind,
        );
    }
    assert_eq!(
        snapshot.revision,
        step[format!("{prefix}Revision")].as_i64().unwrap()
    );
    assert_eq!(snapshot.globals, step[format!("{prefix}Globals")]);
    assert_eq!(documents(sql), step[format!("{prefix}Documents")]);
}
#[test]
#[ignore = "actual source C777 skill/refund/fee/count SQL plus TCP; Actions only"]
fn actual_csharp_low_career_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_LOW_CAREER_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let matrix = source["Matrix"].as_array().unwrap();
    assert!(matrix.len() >= 30);
    let mut paid = 0;
    for case in matrix {
        let before = row(&case["Before"]);
        let target = case["Target"].as_u64().unwrap() as u8;
        let next = crate::career_change::plan(&before, target, 0, false)
            .unwrap()
            .unwrap();
        same_row(
            &next,
            row(&case["After"]),
            "actual source CareerSkills/fee/count matrix",
        );
        assert_eq!(
            case["AfterRevision"].as_i64().unwrap(),
            case["BeforeRevision"].as_i64().unwrap() + 1
        );
        if case["Paid"].as_i64().unwrap() > 0 {
            paid += 1;
        }
    }
    assert!(paid > 0);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_LOW_CAREER_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_low_career_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = connect(&database, &password);
    let variants = source["Variants"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    for variant in variants {
        let role = seed(&mut sql, &account, variant);
        let sibling = row(&variant["Sibling"]);
        let now = variant["Now"].as_u64().unwrap() * 1000;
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
        let (mut main, mut ms, selection) = join(
            addr,
            store.clone(),
            pending.clone(),
            &account,
            "aabbccddee71",
            now,
            Some(&variant["Unselected"]),
            0,
        );
        let initial = variant["SelectionFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        for op in [19, 1141] {
            assert_eq!(last_body(&selection, op), last_body(&initial, op));
        }
        let steps = variant["Steps"].as_array().unwrap();
        assert_eq!(steps.len(), 12);
        for step in &steps[..9] {
            let label = step["Name"].as_str().unwrap();
            eprintln!("C777 {label} positive={}", variant["Positive"]);
            physical(&store, &mut sql, &account, (&role, &sibling), step, false);
            if step["SqlFault"] == true {
                sql.query_drop("CREATE TRIGGER career_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original career SQL failure'").unwrap();
            }
            let frames = command(&mut main, &mut ms, 777, &decode(&step["Body"]));
            if step["SqlFault"] == true {
                sql.query_drop("DROP TRIGGER career_fault").unwrap();
            }
            compare(&frames, &step["Frames"], label);
            physical(&store, &mut sql, &account, (&role, &sibling), step, true);
        }
        {
            let _gate = game.test_services.command_gate.lock().unwrap();
            assert!(
                game.test_services
                    .online
                    .lock()
                    .unwrap()
                    .remove(&role.id)
                    .is_some()
            );
        }
        let (mut live, mut ls, reselected) = join(
            addr,
            store.clone(),
            pending.clone(),
            &account,
            "aabbccddee72",
            now,
            None,
            0,
        );
        let expected = variant["RejoinFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        for op in [19, 1141, 1361] {
            assert_eq!(last_body(&reselected, op), last_body(&expected, op));
        }
        assert_eq!(last_body(&reselected, 1141), [2, 0, 0, 0, 0, 0]);
        let _ = fence(&mut main, &mut ms, true);
        for (step, retired) in [(&steps[9], true), (&steps[10], false)] {
            let label = step["Name"].as_str().unwrap();
            physical(&store, &mut sql, &account, (&role, &sibling), step, false);
            let (stream, seq) = if retired {
                (&mut main, &mut ms)
            } else {
                (&mut live, &mut ls)
            };
            request(stream, seq, 777, &decode(&step["Body"]));
            compare(&fence(stream, seq, retired), &step["Frames"], label);
            physical(&store, &mut sql, &account, (&role, &sibling), step, true);
        }
        for (op, body) in [
            (1715, &[0u8; 16][..]),
            (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
            (35, &[194, 1, 74, 1, 2, 0, 0][..]),
            (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
        ] {
            let _ = command(&mut live, &mut ls, op, body);
        }
        let entered = command(&mut live, &mut ls, 16, &[3, 0, 0, 0, 0]);
        assert!(entered.iter().any(|p| p[..3] == [1, 16, 0] && p[16] == 1));
        let loaded = command(&mut live, &mut ls, 37, &[]);
        compare(
            &[loaded
                .iter()
                .find(|p| p[..3] == [1, 37, 0])
                .unwrap()
                .clone()],
            &json!([variant["DungeonLoadAck"]]),
            "actual ordinary C37",
        );
        let step = &steps[11];
        let before = store.account_snapshot(&account.id).unwrap();
        let docs = documents(&mut sql);
        compare(
            &command(&mut live, &mut ls, 777, &decode(&step["Body"])),
            &step["Frames"],
            "actual Dungeon wrong phase",
        );
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(before.characters, after.characters);
        assert_eq!(before.revision, after.revision);
        assert_eq!(before.globals, after.globals);
        assert_eq!(docs, documents(&mut sql));
        for key in ["Role", "Sibling", "Revision", "Globals", "Documents"] {
            assert_eq!(step[format!("Before{key}")], step[format!("After{key}")]);
        }
        drop(main);
        drop(live);
        game.stop();
    }
    println!(
        "NATIVE_LOW_CAREER_PASS matrix={} paid={paid} variants=2 actual-C777=true fee-count=true expert=true",
        matrix.len()
    );
}
