//! Only normal, authenticated, read-only availability queries against a fixed
//! synthetic fixture. No returned role/account data, no external enumeration.
use super::game_weekly_roster_proof::{Clock, barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::Read;

fn snapshot(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"
    ].into_iter().map(|q|sql.query(q).unwrap()).collect()
}
fn query(stream: &mut TcpStream, seq: &mut u16, body: &[u8], expected: &[u8]) {
    request(stream, seq, 684, body);
    let frames = barrier(stream, seq);
    assert_eq!(frames.len(), 1, "only availability receipt is permitted");
    assert_eq!(frames[0][..3], [1, 172, 2]);
    assert_eq!(&frames[0][16..], expected);
}
fn greeting(stream: &mut TcpStream) {
    let mut head = [0u8; 16];
    stream.read_exact(&mut head).unwrap();
    let n = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&n));
    stream.read_exact(&mut vec![0; n - 16]).unwrap();
}
#[test]
#[ignore = "actual normal auth C684, isolated synthetic loopback SQL only"]
fn native_name_check_tcp() {
    let db = std::env::var("RUST_NAME_CHECK_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_name_check_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_NAME_CHECK_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let now = source["Now"].as_u64().unwrap() * 1000;
    let seconds = (now / 1000) as i64;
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
    let auth = AuthService::new(store.clone(), pending.clone());
    let owner = "weekly_roster_owner";
    let foreign = "synthetic_name_owner";
    for account in [owner, foreign] {
        assert_eq!(
            auth.register(
                &serde_json::to_vec(&json!({"account":account,"password":"economy-test-only"}))
                    .unwrap(),
                seconds
            )
            .unwrap()
            .status,
            200
        );
    }
    let name = |value: &str| {
        NativeEncodedRoleName::from_decoded(
            VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
            value,
        )
        .unwrap()
    };
    let mut a = store
        .create_character(owner, &name("PresentA"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let _ = store
        .create_character(foreign, &name("另一角色"), 0, 0, 50, seconds)
        .unwrap()
        .unwrap();
    let mut state = a.state().unwrap();
    state["character_rename"] = json!({"Source":0,"Granted":0,"NextAllowed":0,"Reserved":{"ReservedA":seconds+86400,"ExpiredA":seconds-86400}});
    a.state_json = state.to_string();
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
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:raw WHERE character_id=:id",
        params! {"raw"=>serde_json::to_string(&a).unwrap(),"id"=>a.id},
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20189,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let initial = snapshot(&mut sql);
    let valid = STANDARD.decode(cases[0]["Body"].as_str().unwrap()).unwrap();
    let mut unauth = TcpStream::connect(addr).unwrap();
    unauth
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    greeting(&mut unauth);
    let mut unauth_seq = 0;
    query(&mut unauth, &mut unauth_seq, &valid, &[0, 1, 0]);
    drop(unauth);
    assert_eq!(snapshot(&mut sql), initial);
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccdedb01", now);
    let initial = snapshot(&mut sql);
    for case in cases {
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected = STANDARD.decode(case["Reply"].as_str().unwrap()).unwrap();
        query(&mut stream, &mut seq, &body, &expected);
        assert_eq!(snapshot(&mut sql), initial, "{}", case["Label"]);
    }
    // An unavailable role read fails closed without dropping the authenticated
    // connection; restore the synthetic table immediately and verify retry.
    sql.query_drop("RENAME TABLE cn100_characters TO cn100_name_check_fixture_hidden")
        .unwrap();
    query(&mut stream, &mut seq, &valid, &[0, 1, 0]);
    sql.query_drop("RENAME TABLE cn100_name_check_fixture_hidden TO cn100_characters")
        .unwrap();
    query(&mut stream, &mut seq, &valid, &[1]);
    assert_eq!(snapshot(&mut sql), initial);
    drop(stream);
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let (mut stream, mut seq) = join(addr, reopened, pending, "aabbccdedb02", now);
    query(&mut stream, &mut seq, &valid, &[1]);
    assert_eq!(snapshot(&mut sql), initial);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_NAME_CHECK_TCP_PASS cases=18 authenticated=true readonly=true privacy=true failure-closed=true retry=true reopen=true"
    );
}
