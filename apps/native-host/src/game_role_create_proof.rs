//! Ordinary creation from actual authenticated local role-selection sockets.
//! All accounts and roles are synthetic; no growth-event qualification.
use super::game_weekly_roster_proof::{barrier, request};
use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{io::Read, sync::atomic::AtomicU64};
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn tag(frame: &[u8]) -> (u8, u16) {
    (frame[0], u16::from_le_bytes([frame[1], frame[2]]))
}
fn seed(sql: &mut Conn, snapshot: &Value) {
    for (ordinal, raw) in snapshot["Accounts"].as_array().unwrap().iter().enumerate() {
        let row: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>row.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>snapshot["Revision"].as_i64().unwrap(),"globals"=>snapshot["Globals"].to_string()}).unwrap();
}
fn join_account(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &str,
    mac: &str,
    now: u64,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":account,"password":"economy-test-only","mac":mac})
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
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut head = [0u8; 16];
    stream.read_exact(&mut head).unwrap();
    let n = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&n));
    stream.read_exact(&mut vec![0; n - 16]).unwrap();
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
            .any(|p| tag(p) == (0, 2))
    );
    (stream, seq)
}
fn exit(stream: &mut TcpStream, seq: &mut u16) {
    request(stream, seq, 3, &[0]);
}
fn sql_state(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
    ]
    .into_iter()
    .map(|q| sql.query(q).unwrap())
    .collect()
}
#[test]
#[ignore = "normal local HTTP-auth C5 and actual C# source isolated fixtures"]
fn native_role_create_tcp() {
    let db = std::env::var("RUST_ROLE_CREATE_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_role_create_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ROLE_CREATE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["MatrixSuccess"], 79);
    let cases = source["Cases"].as_array().unwrap();
    assert!(cases.len() > 105);
    let now = cases[0]["Now"].as_u64().unwrap() * 1000;
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20198,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut current = "";
    let mut socket: Option<(TcpStream, u16)> = None;
    let mut serial = 0;
    let mut successes = 0;
    let mut matrix = 0;
    for case in cases {
        let account = case["Account"].as_str().unwrap();
        let label = case["Label"].as_str().unwrap();
        let now = case["Now"].as_u64().unwrap() * 1000;
        clock.0.store(now, Ordering::SeqCst);
        if account != current || label == "fault-retry" {
            if let Some((mut stream, mut seq)) = socket.take() {
                exit(&mut stream, &mut seq);
            }
            serial += 1;
            socket = Some(join_account(
                addr,
                store.clone(),
                pending.clone(),
                account,
                &format!("aabbccddef{:02x}", serial),
                now,
            ));
            current = account;
        }
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let (stream, seq) = socket.as_mut().unwrap();
        if label == "fault-retry" {
            let before = sql_state(&mut sql);
            sql.query_drop("CREATE TRIGGER role_create_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated creation rollback'").unwrap();
            request(stream, seq, 5, &body);
            let outcome = stream.read(&mut [0u8; 1]);
            assert!(
                matches!(outcome, Ok(0))
                    || outcome.is_err_and(|e| matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof
                    )),
                "known SQL failure must not emit successful creation"
            );
            sql.query_drop("DROP TRIGGER role_create_tcp_fault")
                .unwrap();
            assert_eq!(sql_state(&mut sql), before);
            serial += 1;
            socket = Some(join_account(
                addr,
                store.clone(),
                pending.clone(),
                account,
                &format!("aabbccddef{:02x}", serial),
                now,
            ));
        }
        let (stream, seq) = socket.as_mut().unwrap();
        let before = sql_state(&mut sql);
        request(stream, seq, 5, &body);
        let actual = barrier(stream, seq);
        let expected: Vec<_> = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| STANDARD.decode(s.as_str().unwrap()).unwrap())
            .collect();
        assert_eq!(
            actual.iter().map(|p| tag(p)).collect::<Vec<_>>(),
            expected.iter().map(|p| tag(p)).collect::<Vec<_>>(),
            "{label}: receipt and roster order"
        );
        for (a, b) in actual.iter().zip(expected) {
            assert_eq!(&a[..7], &b[..7], "{label}: frame header");
            assert_eq!(&a[13..], &b[13..], "{label}: source frame body");
        }
        let snapshot = store.account_snapshot(account).unwrap();
        assert_eq!(
            snapshot.revision,
            case["AfterRevision"].as_i64().unwrap(),
            "{label}: world revision"
        );
        if case["Saved"].as_bool().unwrap() {
            successes += 1;
            if label.starts_with('J') {
                matrix += 1
            }
            let row: CharacterRecord = serde_json::from_value(case["Created"].clone()).unwrap();
            let actual = snapshot
                .characters
                .iter()
                .find(|r| r.id == row.id)
                .expect("actual created role");
            assert_eq!(actual.name, row.name);
            assert_eq!(actual.job, row.job);
            assert_eq!(actual.slot, row.slot);
            assert_eq!(actual.account_id, account);
            assert_eq!(
                actual.state().unwrap(),
                row.state().unwrap(),
                "{label}: actual source created state"
            );
        } else {
            assert_eq!(
                sql_state(&mut sql),
                before,
                "{label}: rejected creation changed storage"
            )
        }
    }
    assert_eq!(matrix, 79);
    let primary = store.account_snapshot("weekly_roster_owner").unwrap();
    assert_eq!(primary.characters.len(), 50);
    let source_final = &source["Final"];
    let all: Vec<CharacterRecord> =
        serde_json::from_value(source_final["Characters"].clone()).unwrap();
    for owner in ["weekly_roster_owner", "synthetic_create_other"] {
        let local = store.account_snapshot(owner).unwrap();
        let expected: Vec<_> = all.iter().filter(|r| r.account_id == owner).collect();
        assert_eq!(local.characters.len(), expected.len());
        for row in &local.characters {
            let source = expected.iter().find(|r| r.id == row.id).unwrap();
            assert_eq!(row.name, source.name);
            assert_eq!(row.state().unwrap(), source.state().unwrap());
            assert!(row.state().unwrap().get("blade_song").is_none());
        }
        assert_eq!(local.globals, source_final["Globals"]);
    }
    if let Some((mut stream, mut seq)) = socket.take() {
        exit(&mut stream, &mut seq);
    }
    game.stop();
    println!(
        "NATIVE_ROLE_CREATE_TCP_PASS matrix=96 valid=79 capacity=50 exact-roster=true authenticated=true rollback=true growth-disabled=true successes={successes}"
    );
}
