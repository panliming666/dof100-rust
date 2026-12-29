use super::store_tests::{checkpoint, install};
use crate::{
    sale,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder};
use serde_json::Value;
use std::sync::{Arc, Barrier};

#[test]
#[ignore = "actual fd72 each sale/feedback send failure and isolated storage race"]
fn actual_fd72_temporary_relic_sale_publication_prefixes_and_concurrency() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_RELIC_SALE_PUBLICATION_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(source["SourceCommit"], super::SOURCE);
    let cases = source["Publication"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    let owner = source["Owner"].as_str().unwrap();
    let database = std::env::var("RUST_RELIC_SALE_TEST_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_relicfd72_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_RELIC_SALE_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.strip_prefix("cn100_audit_").is_some_and(
        |suffix| suffix.len() == 12 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    ));
    assert!(password.len() == 48 && password.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut saved = 0;
    let mut prefixes = 0;
    for case in cases {
        println!(
            "TEMPORARY_RELIC_SALE_PUBLICATION_CASE {}",
            case["Name"].as_str().unwrap()
        );
        install(&mut sql, &case["Before"]);
        checkpoint(&mut sql, &store, owner, &case["Before"]);
        let selected: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let outcome =
            sale::execute_fd72_with_terranium(&store, Some(&selected), true, &body, now, None)
                .unwrap();
        assert_eq!(outcome.saved.is_some(), case["Saved"].as_bool().unwrap());
        assert!(!outcome.update_roster);
        saved += usize::from(outcome.saved.is_some());
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let mut accepted = Vec::new();
        let result = sale::publish_fd72(outcome, now, |packet| {
            if accepted.len() == fail_at {
                return Err(StoreError::Unavailable);
            }
            accepted.push(packet);
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(accepted.len(), fail_at);
        assert_eq!(case["Error"], "IOException");
        assert_eq!(case["TransportFailed"], true);
        assert_eq!(accepted.len(), case["Frames"].as_array().unwrap().len());
        for (actual, expected) in accepted.iter().zip(case["Frames"].as_array().unwrap()) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(actual.class, expected[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert!(!actual.compressed);
            assert_eq!(
                actual.body,
                expected[16..],
                "complete retained original prefix"
            );
            prefixes += 1;
        }
        checkpoint(&mut sql, &store, owner, &case["After"]);
        assert_eq!(case["RosterBefore"], case["RosterAfter"]);
    }
    assert_eq!(saved, 4);
    assert_eq!(prefixes, 9);

    // This is storage concurrency from one admitted input, not a claim that
    // two live sessions may bypass the original CurrentPlayer ownership.
    let race = &cases[0];
    install(&mut sql, &race["Before"]);
    let selected: CharacterRecord = serde_json::from_value(race["Selected"].clone()).unwrap();
    let body = STANDARD.decode(race["Body"].as_str().unwrap()).unwrap();
    let now = race["Now"].as_i64().unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let (store, barrier, selected, body) = (
                store.clone(),
                barrier.clone(),
                selected.clone(),
                body.clone(),
            );
            std::thread::spawn(move || {
                barrier.wait();
                sale::execute_fd72_with_terranium(&store, Some(&selected), true, &body, now, None)
                    .unwrap()
            })
        })
        .collect();
    let outcomes: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| outcome.saved.is_some())
            .count(),
        1
    );
    for rejected in outcomes.iter().filter(|outcome| outcome.saved.is_none()) {
        // A loser either read before the successful commit (save-conflict
        // ACK), or afterward (freshly missing item and original feedback).
        assert!(matches!(rejected.packets.len(), 1 | 3));
        assert_eq!(rejected.packets[0].class, 1);
        assert_eq!(rejected.packets[0].opcode, 22);
        assert_eq!(rejected.packets[0].body, [0, 20, 0]);
        for packet in &rejected.packets[1..] {
            assert_eq!((packet.class, packet.opcode), (0, 488));
        }
    }
    checkpoint(&mut sql, &store, owner, &race["After"]);
    println!(
        "NATIVE_TEMPORARY_RELIC_SALE_FD72_PUBLICATION_PASS cases=7 saves=4 frames=9 concurrent_winners=1"
    );
}
