use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    gold_contract_purchase::{self as contract, Perks},
    selection_session::RequestedRoster,
    selection_switch::{source_selected_physical, source_selected_runtime},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::sync::{Arc, Barrier};

fn fixture() -> Value {
    let raw = std::fs::read(std::env::var("CSHARP_GOLD_CONTRACT_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Entry"], "GameServer.BuyGoldContractAsync");
    assert_eq!(source["Cases"].as_array().unwrap().len(), 33);
    source
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn snapshot(source: &Value, value: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: value["Revision"].as_i64().unwrap(),
        globals: value["Globals"].clone(),
        account: serde_json::from_value::<AccountRecord>(source["Account"].clone()).unwrap(),
        characters: value["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value(row.clone()).unwrap())
            .collect(),
    }
}
fn perks(source: &Value) -> Perks {
    Perks {
        room_type: source["Perks"]["RoomType"]
            .as_u64()
            .map(|value| value as u8),
        black_diamond: source["Perks"]["BlackDiamond"].as_bool().unwrap(),
        reward_grade: source["Perks"]["RewardGrade"].as_bool().unwrap(),
        epic: source["Perks"]["Epic"].as_bool().unwrap(),
    }
}

#[test]
#[ignore = "actual c1 TryNativeCashCartAsync front ownership and original binary request parser; supervisor runner only"]
fn actual_csharp_gold_contract_native_front_parser_boundaries() {
    let source = fixture();
    let cases = source["ParserCases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    let mut supported = 0;
    for case in cases {
        let parsed = contract::parse_request(&bytes(&case["Body"]));
        assert_eq!(
            parsed.is_some(),
            case["Supported"].as_bool().unwrap(),
            "actual native front decision {}",
            case["Name"]
        );
        if parsed.is_some() {
            supported += 1;
            assert!(!case["NativeFrontHandled"].as_bool().unwrap());
        }
    }
    assert_eq!(supported, 5);
    println!("RUST_GOLD_CONTRACT_PARSER_SOURCE_PASS cases=19 supported=5");
}

#[test]
#[ignore = "real c1 gold contract original handler, wallet/deadline plan and full per-line premium packets; Actions only"]
fn actual_csharp_gold_contract_catalog_plan_and_packets() {
    let source = fixture();
    assert_eq!(source["Offers"].as_array().unwrap().len(), 4);
    for value in source["Offers"].as_array().unwrap() {
        let offer = contract::offer(value["Product"].as_u64().unwrap() as u32).unwrap();
        assert_eq!(offer.item, value["Item"].as_i64().unwrap());
        assert_eq!(offer.gold, value["Gold"].as_i64().unwrap());
        assert_eq!(u64::from(offer.kind), value["Kind"].as_u64().unwrap());
        assert_eq!(value["Seconds"], 604800);
        assert_eq!(value["Offer"]["Item"], offer.item);
        assert_eq!(value["Offer"]["Count"], 1);
        assert_eq!(value["Offer"]["Cera"], 0);
    }
    let mut succeeded = 0;
    let mut frames = 0;
    for case in source["Cases"].as_array().unwrap() {
        let before = snapshot(&source, &case["Before"]);
        let after = snapshot(&source, &case["After"]);
        let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let request = contract::parse_request(&bytes(&case["Body"])).unwrap();
        assert_eq!(
            u64::from(request.quantity),
            case["Quantity"].as_u64().unwrap()
        );
        let commit_now = case["CommitNow"].as_i64().unwrap();
        let publish_now = case["PublishNow"].as_i64().unwrap();
        assert!(
            case["Start"].as_i64().unwrap() <= commit_now
                && commit_now <= case["End"].as_i64().unwrap()
        );
        assert!(
            case["Start"].as_i64().unwrap() <= publish_now
                && publish_now <= case["End"].as_i64().unwrap()
        );
        let plan = contract::plan(&before, &row, request, commit_now).unwrap();
        if !case["Success"].as_bool().unwrap() {
            if case["FaultTable"].is_null() && case["RawMatchesCurrent"].as_bool().unwrap() {
                assert!(plan.is_none());
            } else {
                assert!(
                    plan.is_some(),
                    "storage/CAS refusal is separate from a valid purchase plan"
                );
            }
            assert_eq!(
                case["Before"], case["After"],
                "declined purchase has no durable write"
            );
            continue;
        }
        succeeded += 1;
        let plan = plan.unwrap();
        assert_eq!(plan.globals, after.globals, "complete world plan");
        let physical = source_selected_physical(&before, &plan.character).unwrap();
        let expected = after
            .characters
            .iter()
            .find(|expected| expected.id == row.id)
            .unwrap();
        assert_eq!(
            physical.state().unwrap(),
            expected.state().unwrap(),
            "complete physical role"
        );
        let mut metadata = physical.clone();
        metadata.state_json = expected.state_json.clone();
        assert_eq!(&metadata, expected, "complete role metadata");
        assert_eq!(
            after.revision,
            before.revision + 1,
            "one gold/deadline transaction"
        );
        for sibling in before.characters.iter().filter(|entry| entry.id != row.id) {
            assert_eq!(
                sibling,
                after
                    .characters
                    .iter()
                    .find(|entry| entry.id == sibling.id)
                    .unwrap(),
                "all sibling physical state remains unchanged"
            );
        }
        let packets =
            contract::success_packets(&after, expected, request, publish_now, perks(&source))
                .unwrap();
        let expected_frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            packets.len(),
            expected_frames.len(),
            "complete original premium and wallet prefix"
        );
        for (packet, expected) in packets.iter().zip(expected_frames) {
            let expected = bytes(expected);
            assert_eq!(packet.class, expected[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert_eq!(packet.body, expected[16..], "full source packet body");
            assert!(!packet.compressed);
            frames += 1;
        }
        // Reject every unsupported cart form without consuming another family.
        let mut foreign = bytes(&case["Body"]);
        foreign[0] = 1;
        assert!(contract::parse_request(&foreign).is_none());
        foreign[0] = 0;
        foreign[1] = 1;
        assert!(contract::parse_request(&foreign).is_none());
        foreign[1] = 0;
        foreign[3] = 1;
        assert!(contract::parse_request(&foreign).is_none());
        foreign[3] = 0;
        foreign.push(0);
        assert!(contract::parse_request(&foreign).is_none());
    }
    assert_eq!(succeeded, 28);
    assert_eq!(frames, 488);
    println!("RUST_GOLD_CONTRACT_SOURCE_PASS commands=33 successes=28 frames={frames}");
}

fn install(sql: &mut Conn, source: &Value, checkpoint: &Value) {
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let account = &source["Account"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:json)",
        params! {"owner"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, row) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let value: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>value.id,"owner"=>&value.account_id,"slot"=>value.slot,"name"=>&value.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn checkpoint(store: &NativeMysqlStore, source: &Value, expected: &Value) {
    let actual = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    assert_eq!(actual.revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(actual.globals, expected["Globals"]);
    let expected = snapshot(source, expected);
    assert_eq!(actual.characters.len(), expected.characters.len());
    for (mut actual, expected) in actual.characters.into_iter().zip(expected.characters) {
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "entire physical SQL state"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "entire SQL role header");
    }
}
fn call(store: &NativeMysqlStore, source: &Value, case: &Value) -> contract::Outcome {
    let snapshot = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let source_selected: CharacterRecord =
        serde_json::from_value(case["Selected"].clone()).unwrap();
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == source_selected.id)
        .unwrap();
    let selected = if case["RawMatchesCurrent"].as_bool().unwrap() {
        let native = source_selected_runtime(&snapshot, physical).unwrap();
        assert_eq!(native.state().unwrap(), source_selected.state().unwrap());
        native
    } else {
        source_selected
    };
    let mut requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
    requested.fixed_revision = case["SelectedFixedRevision"].as_i64();
    let request = contract::parse_request(&bytes(&case["Body"])).unwrap();
    let mut sampled = false;
    contract::execute(
        store,
        Some(&selected),
        request,
        contract::Context {
            current_owner: true,
            requested: Some(&requested),
            perks: perks(source),
        },
        || {
            let key = if sampled {
                "PublishNow"
            } else {
                sampled = true;
                "CommitNow"
            };
            case[key].as_i64().unwrap()
        },
    )
    .unwrap()
}

#[test]
#[ignore = "isolated MySQL atomic gold/deadline save, original faults/repeat/stale selection and concurrent CAS; supervisor runner only"]
fn actual_csharp_gold_contract_sql_atomicity_and_repeated_purchase() {
    let source = fixture();
    let database = std::env::var("RUST_GOLD_CONTRACT_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_gold_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_GOLD_CONTRACT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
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
    for case in source["Cases"].as_array().unwrap() {
        println!("GOLD_CONTRACT_CASE {}", case["Name"].as_str().unwrap());
        install(&mut sql, &source, &case["Before"]);
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            sql.query_drop(format!("CREATE TRIGGER gold_contract_fault BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='gold contract rollback fixture'")).unwrap();
        }
        let result = call(&store, &source, case);
        assert!(result.publication_failure.is_none());
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER gold_contract_fault").unwrap();
        }
        assert_eq!(
            result.prepared.is_some(),
            case["Success"].as_bool().unwrap()
        );
        assert_eq!(
            result.packets.len(),
            case["Frames"].as_array().unwrap().len()
        );
        for (packet, expected) in result
            .packets
            .iter()
            .zip(case["Frames"].as_array().unwrap())
        {
            let expected = bytes(expected);
            assert_eq!(packet.class, expected[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert_eq!(packet.body, expected[16..]);
        }
        checkpoint(&store, &source, &case["After"]);
    }
    let case = &source["Cases"][0];
    install(&mut sql, &source, &case["Before"]);
    let before = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let physical = &before.characters[0];
    let selected = source_selected_runtime(&before, physical).unwrap();
    let requested = RequestedRoster::from_physical(&before, physical).unwrap();
    let request = contract::parse_request(&bytes(&case["Body"])).unwrap();
    let context_perks = perks(&source);
    let barrier = Arc::new(Barrier::new(3));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let store = store.clone();
        let case = case.clone();
        let barrier = barrier.clone();
        let selected = selected.clone();
        let requested = requested.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            let mut sampled = false;
            contract::execute(
                &store,
                Some(&selected),
                request,
                contract::Context {
                    current_owner: true,
                    requested: Some(&requested),
                    perks: context_perks,
                },
                || {
                    let key = if sampled {
                        "PublishNow"
                    } else {
                        sampled = true;
                        "CommitNow"
                    };
                    case[key].as_i64().unwrap()
                },
            )
            .unwrap()
        }));
    }
    barrier.wait();
    let outcomes: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| outcome.prepared.is_some())
            .count(),
        1
    );
    checkpoint(&store, &source, &case["After"]);
    println!("RUST_GOLD_CONTRACT_SQL_SOURCE_PASS commands=33 concurrent_winners=1");
}

#[test]
#[ignore = "run after gold SQL schema setup: actual original late publication error retains durable grant and exact wire prefix"]
fn actual_csharp_gold_contract_late_publication_failure_keeps_commit_and_prefix() {
    let source = fixture();
    let case = &source["PublicationFault"];
    assert_eq!(case["Error"], "NullReferenceException");
    assert!(case["RawMatchesCurrent"].as_bool().unwrap());
    assert!(case["Before"]["Globals"]["PcRoomClaims"].is_null());
    let database = std::env::var("RUST_GOLD_CONTRACT_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_gold_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_GOLD_CONTRACT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::open(config).unwrap();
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
    install(&mut sql, &source, &case["Before"]);
    let outcome = call(&store, &source, case);
    assert!(
        outcome.prepared.is_some(),
        "publication error cannot undo the committed role/world"
    );
    assert_eq!(outcome.publication_failure, Some(StoreError::InvalidRecord));
    assert_eq!(outcome.packets.len(), 3);
    for (packet, expected) in outcome
        .packets
        .iter()
        .zip(case["Frames"].as_array().unwrap())
    {
        let expected = bytes(expected);
        assert_eq!(packet.class, expected[0]);
        assert_eq!(
            packet.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert_eq!(
            packet.body,
            expected[16..],
            "complete pre-failure success prefix"
        );
        assert!(!packet.compressed);
    }
    assert_eq!(
        outcome
            .packets
            .iter()
            .map(|packet| packet.opcode)
            .collect::<Vec<_>>(),
        [64, 1755, 66]
    );
    checkpoint(&store, &source, &case["After"]);
    println!("RUST_GOLD_CONTRACT_PREFIX_SOURCE_PASS cases=1 frames=3");
}
