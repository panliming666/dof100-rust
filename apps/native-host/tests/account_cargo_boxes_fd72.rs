use dof100_native_host::account_cargo_moves::{confirmed_box_metadata, confirmed_box_policy};
use serde_json::Value;

#[test]
#[ignore = "actual fd72 original policy matrix and embedded factory metadata; no MySQL/TCP"]
fn actual_fd72_account_cargo_three_boxes_binding_policy() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_ACCOUNT_BOXES_FD72_METADATA_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 134_217_728);
    let document: Value = serde_json::from_slice(&bytes).unwrap();
    let source = if document.get("Metadata").is_some() {
        document["Metadata"].clone()
    } else {
        document
    };
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["FactoryBindings"], 0);
    assert_eq!(source["Items"].as_array().unwrap().len(), 3);
    assert_eq!(source["PolicyCases"].as_array().unwrap().len(), 54);
    assert_eq!(
        confirmed_box_metadata().unwrap(),
        source,
        "complete original generated rule metadata"
    );
    for case in source["PolicyCases"].as_array().unwrap() {
        assert_eq!(
            confirmed_box_policy(
                case["Item"].as_i64().unwrap(),
                case["Binding"].as_str(),
                case["Unsealed"].as_bool().unwrap()
            ),
            case["Allowed"].as_bool().unwrap()
        );
    }
    for excluded in source["Excluded"].as_array().unwrap() {
        for unsealed in [false, true] {
            assert!(!confirmed_box_policy(
                excluded["Item"].as_i64().unwrap(),
                excluded["Binding"].as_str(),
                unsealed
            ));
        }
    }
    for item in source["Items"].as_array().unwrap() {
        assert_eq!(
            (item["Start"].as_i64(), item["End"].as_i64()),
            (Some(65), Some(120))
        );
        assert_eq!(
            item["Capacity"],
            if item["Item"] == 490711030 {
                1000
            } else {
                i32::MAX
            }
        );
        assert_eq!(item["Separate"], false);
        assert_eq!(item["VoucherDays"], 0);
        assert!(confirmed_box_policy(
            item["Item"].as_i64().unwrap(),
            item["Binding"].as_str(),
            false
        ));
        assert!(!confirmed_box_policy(
            item["Item"].as_i64().unwrap(),
            Some("[trade]"),
            false
        ));
    }
    println!("RUST_ACCOUNT_BOXES_FD72_POLICY_PASS boxes=3 bindings=54 mysql=false tcp=false");
}

use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    account_cargo_moves as boxes,
    selection_session::RequestedRoster,
    selection_switch::{source_selected_physical, source_selected_runtime},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use std::sync::{Arc, Barrier};
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn full_fixture() -> Value {
    let data =
        std::fs::read(std::env::var("CSHARP_ACCOUNT_BOXES_FD72_SOURCE_JSON").unwrap()).unwrap();
    assert!(data.len() <= 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 60);
    source
}
fn snapshot(source: &Value, point: &Value) -> NativeAccountSnapshot {
    let owner = source["Owner"].as_str().unwrap();
    NativeAccountSnapshot {
        revision: point["Revision"].as_i64().unwrap(),
        globals: point["Globals"].clone(),
        account: serde_json::from_value(
            point["Accounts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["Id"] == owner)
                .unwrap()
                .clone(),
        )
        .unwrap(),
        characters: point["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["AccountId"] == owner)
            .map(|row| serde_json::from_value(row.clone()).unwrap())
            .collect(),
    }
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "complete role state"
    );
    let mut actual = actual.clone();
    actual.state_json = expected.state_json.clone();
    assert_eq!(&actual, expected, "complete role header");
}
fn packets(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        assert_eq!(actual.class, expected[0]);
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert_eq!(actual.body, expected[16..], "complete original packet body");
        assert!(!actual.compressed);
    }
}

fn install(sql: &mut Conn, checkpoint: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in checkpoint["Accounts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, raw) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    for document in checkpoint["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)", params! {"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"]
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(rows.len(), expected["Rows"].as_array().unwrap().len());
    for (actual, expected) in rows.into_iter().zip(expected["Rows"].as_array().unwrap()) {
        let mut actual: CharacterRecord = serde_json::from_str(&actual).unwrap();
        let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "complete physical state"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "complete role metadata");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(
        accounts
            .into_iter()
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
            .collect::<Vec<_>>(),
        *expected["Accounts"].as_array().unwrap()
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        expected["Documents"].as_array().unwrap().len()
    );
    for ((key, revision, payload), expected) in documents
        .into_iter()
        .zip(expected["Documents"].as_array().unwrap())
    {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            expected["Payload"]
        );
    }
}

fn input(
    store: &NativeMysqlStore,
    source: &Value,
    case: &Value,
) -> (CharacterRecord, RequestedRoster) {
    let current = store
        .account_snapshot(source["Owner"].as_str().unwrap())
        .unwrap();
    let original: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
    let physical = current
        .characters
        .iter()
        .find(|row| row.id == original.id)
        .unwrap();
    let mut selected = original.clone();
    if case["RawMatchesCurrent"].as_bool().unwrap() {
        selected.state_json = source_selected_runtime(&current, physical)
            .unwrap()
            .state_json;
        same_row(&selected, &original);
    }
    let mut old = RequestedRoster::from_physical(&current, physical).unwrap();
    assert_eq!(
        serde_json::to_value(old.fixed_revision).unwrap(),
        case["CurrentFixedRevision"]
    );
    old.fixed_revision = case["SelectedFixedRevision"].as_i64();
    old.row = selected.clone();
    (selected, old)
}
#[test]
#[ignore = "actual fd72 original three-box native warehouse plans; supervisor source fixture"]
fn actual_fd72_account_cargo_three_boxes_source_plan() {
    let source = full_fixture();
    let mut successes = 0;
    for case in source["Cases"].as_array().unwrap() {
        let before = snapshot(&source, &case["Before"]);
        let selected: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let physical = source_selected_physical(&before, &selected).unwrap();
        let request = boxes::parse_request(&decode(&case["Body"])).unwrap();
        let plan =
            boxes::confirmed_box_plan(&before, &physical, request, case["Now"].as_i64().unwrap())
                .unwrap();
        if case["Success"].as_bool().unwrap() {
            successes += 1;
            let (character, globals, target) = plan.unwrap();
            let after = snapshot(&source, &case["After"]);
            same_row(
                &character,
                after
                    .characters
                    .iter()
                    .find(|row| row.id == selected.id)
                    .unwrap(),
            );
            assert_eq!(globals, after.globals);
            let ack = decode(&case["Frames"][0]);
            assert_eq!(
                target,
                i32::from(u16::from_le_bytes(ack[25..27].try_into().unwrap()))
            );
        } else {
            assert_eq!(case["Before"], case["After"]);
            if !case["FaultTable"].is_null()
                || !case["RawMatchesCurrent"].as_bool().unwrap()
                || case["SelectedFixedRevision"] != case["CurrentFixedRevision"]
            {
                assert!(plan.is_some());
            } else {
                assert!(plan.is_none());
            }
        }
    }
    assert_eq!(successes, 24);
    println!("RUST_ACCOUNT_BOXES_FD72_PLAN_PASS cases=60 success=24");
}
#[test]
#[ignore = "actual fd72 SQL shared warehouse/role atomicity, complete frames and old credential concurrency"]
fn actual_fd72_account_cargo_three_boxes_source_sql() {
    let source = full_fixture();
    let database = std::env::var("RUST_ACCOUNT_BOXES_FD72_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_boxfd72_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_ACCOUNT_BOXES_FD72_SQL_USER").unwrap();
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
        println!("ACCOUNT_BOXES_FD72_CASE {}", case["Name"].as_str().unwrap());
        install(&mut sql, &case["Before"]);
        let (selected, old) = input(&store, &source, case);
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            sql.query_drop(format!("CREATE TRIGGER account_box_guard BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'")).unwrap();
        }
        let result = boxes::execute_confirmed_boxes(
            &store,
            Some(&selected),
            Some(&old),
            true,
            "Town",
            boxes::parse_request(&decode(&case["Body"])).unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap()
        .unwrap();
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER account_box_guard").unwrap();
        }
        assert_eq!(
            result.prepared.is_some(),
            case["Success"].as_bool().unwrap() || case["Resync"].as_bool().unwrap()
        );
        assert!(result.publication_failure.is_none());
        packets(&result.packets, &case["Frames"]);
        frames += result.packets.len();
        checkpoint(&mut sql, &case["After"]);
    }
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "deposit-490710858")
        .unwrap();
    install(&mut sql, &case["Before"]);
    let (selected, old) = input(&store, &source, case);
    let gate = Arc::new(Barrier::new(3));
    let body = decode(&case["Body"]);
    let mut threads = Vec::new();
    for _ in 0..2 {
        let (store, selected, old, gate, body) = (
            store.clone(),
            selected.clone(),
            old.clone(),
            gate.clone(),
            body.clone(),
        );
        let now = case["Now"].as_i64().unwrap();
        threads.push(std::thread::spawn(move || {
            gate.wait();
            boxes::execute_confirmed_boxes(
                &store,
                Some(&selected),
                Some(&old),
                true,
                "Town",
                boxes::parse_request(&body).unwrap(),
                now,
            )
            .unwrap()
            .unwrap()
        }));
    }
    gate.wait();
    let results: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(
        results
            .iter()
            .filter(|result| result.packets[0].body[0] == 1)
            .count(),
        1
    );
    checkpoint(&mut sql, &case["After"]);
    assert_eq!(frames, 114);
    println!("RUST_ACCOUNT_BOXES_FD72_SQL_PASS cases=60 frames=114 concurrent_winners=1");
}
