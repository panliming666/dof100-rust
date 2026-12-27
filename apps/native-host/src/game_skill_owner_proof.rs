use super::*;
use crate::{
    auth::AuthService,
    premium_state::PremiumView,
    skill_edit,
    skills::{NativeTpCatalog, skill19_body},
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_skill_source_metadata::original_skill_source_metadata;
use dof100_wire::encode_native_server_packet;
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::io::{Read, Write};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn same(actual: CharacterRecord, mut expected: CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, expected);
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
fn seed(
    sql: &mut Conn,
    account: &AccountRecord,
    rows: &Value,
    globals: &Value,
    revision: i64,
) -> Vec<CharacterRecord> {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    let rows: Vec<CharacterRecord> = serde_json::from_value(rows.clone()).unwrap();
    for (ordinal, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",
            params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>globals.to_string()},
    )
    .unwrap();
    rows
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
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
fn drain_to_idle(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames.push(frame(stream).unwrap());
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(frame) => frames.push(frame),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(err) => panic!("unexpected TCP closure: {err}"),
        }
        assert!(frames.len() < 1000);
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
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
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":"skill-test-only","mac":mac})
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
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 0 && opcode(f) == 2)
    );
    request(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq)
}

#[test]
#[ignore = "actual pinned CSharp career matrix and real native TCP retired owner fixture, MySQL, Actions only"]
fn actual_csharp_skill_edit_matrix_and_retired_native_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_EDIT_MATRIX_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    let catalog = NativeTpCatalog::pinned().unwrap();
    let mut ids = 0;
    for job in 0..16u8 {
        let actual: Vec<u16> = (0..=u16::MAX)
            .filter(|&id| {
                original_skill_source_metadata(job, id).is_ok() || catalog.knows(job, u32::from(id))
            })
            .collect();
        let expected: Vec<u16> =
            serde_json::from_value(source["Directory"][job.to_string()].clone()).unwrap();
        assert_eq!(actual, expected, "complete C# known skill IDs career {job}");
        ids += actual.len();
    }
    assert_eq!(ids, 3755);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_EDIT_MATRIX_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_edit_matrix_rust_")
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
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 80);
    let mut saves = 0;
    for case in cases {
        let before = seed(
            &mut sql,
            &account,
            &case["BeforeRows"],
            &case["BeforeGlobals"],
            case["BeforeRevision"].as_i64().unwrap(),
        );
        let selected = row(&case["SelectedBefore"]);
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_i64().unwrap();
        let result = skill_edit::execute(
            &store,
            Some(&selected),
            Some(&account.id),
            "Town",
            op,
            &decode(&case["Body"]),
            now,
        )
        .unwrap();
        let success = case["Success"].as_bool().unwrap();
        assert_eq!(
            result.saved.is_some(),
            success,
            "{}/{}",
            case["Job"],
            case["Name"]
        );
        let reference = decode(&case["Frame"]);
        assert_eq!(
            encode_native_server_packet(
                MessageKey {
                    class: 1,
                    opcode: op
                },
                u16::from_le_bytes(reference[11..13].try_into().unwrap()),
                &result.ack,
                false
            )
            .unwrap(),
            reference
        );
        let physical = store.account_snapshot(&account.id).unwrap();
        assert_eq!(physical.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(physical.globals, case["AfterGlobals"]);
        let expected: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(physical.characters.len(), 16);
        for (got, want) in physical.characters.iter().cloned().zip(expected) {
            same(got, want);
        }
        if !success {
            assert_eq!(physical.characters, before);
        }
        let actual = if let Some(saved) = result.saved {
            saves += 1;
            saved.character
        } else {
            selected
        };
        same(actual.clone(), row(&case["SelectedAfter"]));
        let contract = PremiumView::read(&physical.globals, &account.id)
            .unwrap()
            .skill_contract(now);
        assert_eq!(
            skill19_body(&actual, catalog, contract).unwrap(),
            decode(&case["Panel19"]),
            "N19 {}/{}",
            case["Job"],
            case["Name"]
        );
    }
    assert_eq!(saves, 48);
    let stale = seed(
        &mut sql,
        &account,
        &source["StaleRows"],
        &source["StaleGlobals"],
        source["StaleRevision"].as_i64().unwrap(),
    );
    let id = stale[0].id;
    let now = cases[0]["Now"].as_u64().unwrap() * 1000;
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
    let (mut old, mut old_seq) = join(
        addr,
        store.clone(),
        pending.clone(),
        &account,
        "aabbccddee77",
        now,
    );
    // Actual source normally refuses a second live owner. This test-only
    // fixture invalidates the old registry identity without altering its
    // selected row or socket. The next login and both old requests are real.
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        let mut online = game.test_services.online.lock().unwrap();
        assert_eq!(online.remove(&id), Some(1));
    }
    let (mut new, mut new_seq) = join(addr, store.clone(), pending, &account, "aabbccddee78", now);
    assert_eq!(game.test_services.online.lock().unwrap().get(&id), Some(&2));
    let prior = store.account_snapshot(&account.id).unwrap();
    let retired = source["Retired"].as_array().unwrap();
    assert_eq!(retired.len(), 2);
    for case in retired {
        let op = case["Opcode"].as_u64().unwrap() as u16;
        request(&mut old, &mut old_seq, op, &decode(&case["Body"]));
        let frames = drain_to_idle(&mut old);
        assert_eq!(frames.len(), 1);
        assert_eq!(&frames[0][..3], &decode(&case["Frame"])[..3]);
        assert_eq!(&frames[0][16..], &decode(&case["Frame"])[16..]);
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(after.revision, prior.revision);
        assert_eq!(after.globals, prior.globals);
        assert_eq!(after.characters, prior.characters);
    }
    request(&mut new, &mut new_seq, 28, &decode(&retired[0]["Body"]));
    let active = drain_to_idle(&mut new);
    assert_eq!(active.len(), 1);
    assert_eq!(active[0][16], 1);
    assert!(store.account_snapshot(&account.id).unwrap().revision > prior.revision);
    drop(old);
    drop(new);
    game.stop();
    println!(
        "NATIVE_SKILL_EDIT_MATRIX_PASS jobs=16 directory={ids} cases={} saves={saves} retired=2 actual-tcp=true",
        cases.len()
    );
}

#[path = "notice_prefetch_proof.rs"]
mod notice_prefetch_proof;

#[path = "receipt_lexical_proof.rs"]
mod receipt_lexical_proof;

#[path = "weekly_mail_proof.rs"]
mod weekly_mail_proof;

#[path = "capacity_wallet_cas_proof.rs"]
mod capacity_wallet_cas_proof;

#[path = "mail_state_proof.rs"]
mod mail_state_proof;

#[path = "mail_null_proof.rs"]
mod mail_null_proof;

#[path = "mail_silent_proof.rs"]
mod mail_silent_proof;

#[path = "fixed_host_proof.rs"]
mod fixed_host_proof;
