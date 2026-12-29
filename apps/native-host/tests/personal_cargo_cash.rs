use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    personal_cargo_expansion as expansion,
    selection_session::RequestedRoster,
    selection_switch::source_selected_runtime,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::sync::{Arc, Barrier};

fn fixture() -> Value {
    let raw =
        std::fs::read(std::env::var("CSHARP_PERSONAL_CARGO_CASH_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Entry"], "GameServer.DispatchCoreAsync:64");
    assert_eq!(source["Cases"].as_array().unwrap().len(), 64);
    source
}
fn bytes(raw: &Value) -> Vec<u8> {
    STANDARD.decode(raw.as_str().unwrap()).unwrap()
}
fn snapshot(source: &Value, value: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: value["Revision"].as_i64().unwrap(),
        globals: value["Globals"].clone(),
        account: serde_json::from_value(source["Account"].clone()).unwrap(),
        characters: value["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value(row.clone()).unwrap())
            .collect(),
    }
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    let a = actual.state().unwrap();
    let e = expected.state().unwrap();
    if a != e {
        for key in [
            "inventory",
            "equipment",
            "gold",
            "cera",
            "inventory_expansion_stage",
            "skill_switch_cn",
        ] {
            println!(
                "PERSONAL_CARGO_CASH_ROW_FIELD {key} equal={}",
                a.get(key) == e.get(key)
            );
        }
        if let Some((a, e)) = a
            .get("inventory")
            .and_then(Value::as_array)
            .zip(e.get("inventory").and_then(Value::as_array))
        {
            println!(
                "PERSONAL_CARGO_CASH_ROW_INVENTORY actual={} source={}",
                a.len(),
                e.len()
            );
            for (index, (a, e)) in a
                .iter()
                .zip(e)
                .enumerate()
                .filter(|(_, (a, e))| a != e)
                .take(5)
            {
                println!(
                    "PERSONAL_CARGO_CASH_ROW_ITEM index={index} slot={} item={} quantity={} whole={}",
                    a.get(0) == e.get(0),
                    a.get(1) == e.get(1),
                    a.get(2) == e.get(2),
                    a == e
                );
            }
        }
    }
    assert_eq!(a, e, "complete physical role state");
    let mut metadata = actual.clone();
    metadata.state_json = expected.state_json.clone();
    assert_eq!(&metadata, expected, "all role headers");
}
fn packets(actual: &[EntryPacket], source: &Value) {
    let expected = source.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = bytes(expected);
        assert_eq!(actual.class, expected[0]);
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert_eq!(actual.body, expected[16..], "complete original packet body");
        assert!(!actual.compressed);
    }
}
fn install(sql: &mut Conn, source: &Value, value: &Value) {
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let account = &source["Account"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, raw) in value["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>value["Revision"].as_i64().unwrap(),"globals"=>value["Globals"].to_string()}).unwrap();
}
fn checkpoint(store: &NativeMysqlStore, source: &Value, expected: &Value) {
    let actual = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let expected = snapshot(source, expected);
    assert_eq!(actual.revision, expected.revision);
    assert_eq!(actual.globals, expected.globals, "complete world");
    assert_eq!(actual.characters.len(), expected.characters.len());
    for (actual, expected) in actual.characters.iter().zip(&expected.characters) {
        same_row(actual, expected);
    }
}

#[test]
#[ignore = "actual c1 original C64 core capacity/catalog/legacy stage and physical plan; supervisor source runner"]
fn actual_csharp_personal_cargo_cash_catalog_and_legacy_stage_plan() {
    let source = fixture();
    assert_eq!(source["Offers"].as_array().unwrap().len(), 16);
    for value in source["Offers"].as_array().unwrap() {
        let (stage, price) = expansion::offer(value["Product"].as_u64().unwrap() as u32).unwrap();
        assert_eq!(stage as u64, value["Stage"].as_u64().unwrap());
        assert_eq!(price, value["Offer"]["Cera"].as_i64().unwrap());
        assert_eq!(value["Offer"]["Count"], 1);
    }
    let mut successes = 0;
    for case in source["Cases"].as_array().unwrap() {
        let before = snapshot(&source, &case["Before"]);
        let selected: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        if case["Name"] == "old-header-level-rollback" {
            let current: CharacterRecord =
                serde_json::from_value(case["CurrentBefore"].clone()).unwrap();
            assert!(case["RawMatchesCurrent"].as_bool().unwrap());
            assert_eq!(
                selected.state_json, current.state_json,
                "actual source raw CAS witness"
            );
            assert_eq!((selected.level, current.level), (60, 61));
        }
        let row =
            dof100_native_host::selection_switch::source_selected_physical(&before, &selected)
                .unwrap();
        let request = (
            case["Product"].as_u64().unwrap() as u32,
            case["Count"].as_u64().unwrap() as usize,
        );
        let plan = expansion::plan(
            &before,
            &row,
            request.0,
            request.1,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        if case["Success"].as_bool().unwrap() {
            successes += 1;
            let after = snapshot(&source, &case["After"]);
            same_row(
                &plan.unwrap(),
                after
                    .characters
                    .iter()
                    .find(|row| row.id == selected.id)
                    .unwrap(),
            );
            assert_eq!(after.revision, before.revision + 1);
        } else {
            assert_eq!(case["Before"], case["After"]);
            if !case["FaultTable"].is_null()
                || !case["RawMatchesCurrent"].as_bool().unwrap()
                || case["SelectedFixedRevision"] != case["CurrentFixedRevision"]
            {
                assert!(
                    plan.is_some(),
                    "valid plan remains separate from original storage/CAS refusal"
                );
            } else {
                assert!(plan.is_none());
            }
        }
    }
    assert_eq!(successes, 24);
    println!("RUST_PERSONAL_CARGO_CASH_SOURCE_PASS commands=64 successes=24 offers=16");
}

fn input(
    store: &NativeMysqlStore,
    source: &Value,
    case: &Value,
) -> (CharacterRecord, RequestedRoster) {
    let snapshot = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let original: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == original.id)
        .unwrap();
    let mut requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
    assert_eq!(
        requested.fixed_revision,
        case["CurrentFixedRevision"].as_i64()
    );
    requested.fixed_revision = case["SelectedFixedRevision"].as_i64();
    let selected = if case["RawMatchesCurrent"].as_bool().unwrap() {
        let mut native = original.clone();
        native.state_json = source_selected_runtime(&snapshot, physical)
            .unwrap()
            .state_json;
        same_row(&native, &original);
        native
    } else {
        original
    };
    requested.row = selected.clone();
    (selected, requested)
}

#[test]
#[ignore = "actual c1 C64 original saves versus isolated SQL and same captured credential race; supervisor MySQL runner"]
fn actual_csharp_personal_cargo_cash_sql_cera_mirror_faults_and_concurrency() {
    let source = fixture();
    let database = std::env::var("RUST_PERSONAL_CARGO_CASH_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_personalcash_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_PERSONAL_CARGO_CASH_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut frames = 0;
    for case in source["Cases"].as_array().unwrap() {
        println!(
            "PERSONAL_CARGO_CASH_CASE {}",
            case["Name"].as_str().unwrap()
        );
        install(&mut sql, &source, &case["Before"]);
        let (selected, requested) = input(&store, &source, case);
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            sql.query_drop(format!("CREATE TRIGGER bag_cash_guard BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'")).unwrap();
        }
        let result = expansion::execute_requested(
            &store,
            Some(&selected),
            Some(&requested),
            true,
            &bytes(&case["Body"]),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap()
        .unwrap();
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER bag_cash_guard").unwrap();
        }
        assert_eq!(
            result.prepared.is_some(),
            case["Success"].as_bool().unwrap()
        );
        packets(&result.packets, &case["Frames"]);
        frames += result.packets.len();
        checkpoint(&store, &source, &case["After"]);
        if let Some(saved) = result.prepared {
            let expected = snapshot(&source, &case["After"]);
            same_row(
                &saved.character,
                expected
                    .characters
                    .iter()
                    .find(|row| row.id == selected.id)
                    .unwrap(),
            );
        }
    }
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "stage-0")
        .unwrap();
    install(&mut sql, &source, &case["Before"]);
    let (selected, requested) = input(&store, &source, case);
    let body = bytes(&case["Body"]);
    let barrier = Arc::new(Barrier::new(3));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let (store, selected, requested, barrier) = (
            store.clone(),
            selected.clone(),
            requested.clone(),
            barrier.clone(),
        );
        let now = case["Now"].as_i64().unwrap();
        let body = body.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            expansion::execute_requested(
                &store,
                Some(&selected),
                Some(&requested),
                true,
                &body,
                now,
            )
            .unwrap()
            .unwrap()
        }));
    }
    barrier.wait();
    let results: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(
        results
            .iter()
            .filter(|result| result.prepared.is_some())
            .count(),
        1
    );
    checkpoint(&store, &source, &case["After"]);
    assert_eq!(frames, 152);
    println!(
        "RUST_PERSONAL_CARGO_CASH_SQL_SOURCE_PASS commands=64 frames=152 concurrent_winners=1"
    );
}
