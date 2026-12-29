use dof100_native_host::myth_light_fd72;
use serde_json::Value;
#[test]
#[ignore = "actual fd72 single-template classification and isolated factory metadata"]
fn actual_fd72_myth_light_material_classification() {
    let source = full_fixture();
    assert_eq!(myth_light_fd72::metadata().unwrap(), source["Metadata"]);
    let data = &source["Metadata"];
    assert_eq!(data["Start"], 121);
    assert_eq!(data["End"], 176);
    assert_eq!(data["Binding"], "[account]");
    assert_eq!(data["Capacity"], i32::MAX);
    assert!(data["SealedAllowed"].as_bool().unwrap() && data["UnsealedAllowed"].as_bool().unwrap());
    println!("RUST_MYTH_LIGHT_FD72_METADATA_PASS items=1");
}
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    selection_session::RequestedRoster,
    selection_switch::source_selected_runtime,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use std::sync::{Arc, Barrier};
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn full_fixture() -> Value {
    let data = std::fs::read(std::env::var("CSHARP_MYTH_LIGHT_FD72_SOURCE_JSON").unwrap()).unwrap();
    assert!(data.len() <= 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 43);
    source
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
#[ignore = "actual fd72 SQL shared warehouse/role atomicity, complete frames and old credential concurrency"]
fn actual_fd72_myth_light_custody_source_sql() {
    let source = full_fixture();
    let database = std::env::var("RUST_MYTH_LIGHT_FD72_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_mythfd72_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_MYTH_LIGHT_FD72_SQL_USER").unwrap();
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
        println!("MYTH_LIGHT_FD72_CASE {}", case["Name"].as_str().unwrap());
        install(&mut sql, &case["Before"]);
        let (selected, old) = input(&store, &source, case);
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            sql.query_drop(format!("CREATE TRIGGER account_box_guard BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'")).unwrap();
        }
        let result = execute(
            &store,
            &selected,
            &old,
            &decode(&case["Body"]),
            case["Now"].as_i64().unwrap(),
        );
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER account_box_guard").unwrap();
        }
        assert_eq!(
            result.prepared.is_some(),
            case["Success"].as_bool().unwrap() || case["Resync"].as_bool().unwrap()
        );
        packets(&result.packets, &case["Frames"]);
        frames += result.packets.len();
        checkpoint(&mut sql, &case["After"]);
    }
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "deposit-account")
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
            execute(&store, &selected, &old, &body, now)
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
    assert_eq!(frames, 82);
    println!("RUST_MYTH_LIGHT_FD72_SQL_PASS cases=43 frames=82 concurrent_winners=1");
}

fn execute(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    old: &RequestedRoster,
    body: &[u8],
    now: i64,
) -> dof100_native_host::personal_cargo::RequestedMoveResult {
    assert!(myth_light_fd72::request_for(body, Some(selected), now).unwrap());
    if let Some(request) = dof100_native_host::account_cargo_moves::parse_request(body) {
        dof100_native_host::account_cargo_moves::execute_requested(
            store,
            Some(selected),
            Some(old),
            "Town",
            request,
            now,
        )
    } else if let Some(request) = dof100_native_host::personal_cargo::parse_personal_request(body) {
        dof100_native_host::personal_cargo::execute_requested(
            store,
            Some(selected),
            Some(old),
            "Town",
            request,
            now,
        )
    } else {
        dof100_native_host::main_bag_moves::execute_requested(
            store,
            Some(selected),
            Some(old),
            "Town",
            dof100_native_host::main_bag_moves::parse_request(body).unwrap(),
            now,
        )
    }
    .unwrap()
    .unwrap()
}
#[test]
#[ignore = "actual fd72 repair saves, rollback, restart and concurrency after custody SQL initialization"]
fn actual_fd72_myth_light_repair_source_sql() {
    use dof100_native_host::selection_switch::{SelectionStage, plan_stage};
    let data = std::fs::read(std::env::var("CSHARP_MYTH_LIGHT_FD72_SOURCE_JSON").unwrap()).unwrap();
    assert!(data.len() <= 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RepairOnly"], true);
    assert!(source["Cases"].as_array().unwrap().is_empty());
    let cases = source["Repairs"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let database = std::env::var("RUST_MYTH_LIGHT_FD72_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_mythfd72_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_MYTH_LIGHT_FD72_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(user.clone()))
            .pass(Some(password.clone())),
    )
    .unwrap();
    let owner = source["Owner"].as_str().unwrap();
    let (mut attempted, mut saved) = (0, 0);
    for case in cases {
        println!(
            "MYTH_LIGHT_REPAIR_FD72_CASE {}",
            case["Name"].as_str().unwrap()
        );
        install(&mut sql, &case["Before"]);
        let snapshot = store.account_snapshot(owner).unwrap();
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let row = snapshot
            .characters
            .iter()
            .find(|row| row.id == input.id)
            .unwrap();
        same_row(&source_selected_runtime(&snapshot, row).unwrap(), &input);
        let plan = plan_stage(
            &snapshot,
            row,
            SelectionStage::MythLight,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(plan.attempted, !case["Plan"].is_null());
        if let Some(raw) = case["Plan"].as_str() {
            attempted += 1;
            let mut physical: Value = serde_json::from_str(raw).unwrap();
            assert_eq!(
                snapshot.globals["AccountFixedMaterials"][owner]["Counts"][0],
                23
            );
            physical["inventory"].as_array_mut().unwrap().retain(|raw| {
                !raw[0]
                    .as_i64()
                    .is_some_and(|slot| (363..=374).contains(&slot))
            });
            assert_eq!(
                plan.next.state().unwrap(),
                physical,
                "complete original repair plan after physical fixed projection"
            );
        }
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_characters" | "cn100_world"));
            sql.query_drop(format!("CREATE TRIGGER myth_repair_guard BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'")).unwrap();
        }
        let result = store.save_selection_stage(&snapshot, &plan);
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER myth_repair_guard").unwrap();
            assert!(result.is_err());
        } else {
            let result = result.unwrap();
            assert_eq!(result.attempted, case["Saved"].as_bool().unwrap());
            if result.attempted {
                saved += 1;
            }
        }
        checkpoint(&mut sql, &case["After"]);
        let reopened = NativeMysqlStore::open(config())
            .unwrap()
            .account_snapshot(owner)
            .unwrap();
        let expected: CharacterRecord = serde_json::from_value(
            case["After"]["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|raw| raw["Id"] == input.id)
                .unwrap()
                .clone(),
        )
        .unwrap();
        same_row(
            reopened
                .characters
                .iter()
                .find(|row| row.id == input.id)
                .unwrap(),
            &expected,
        );
    }
    assert_eq!((attempted, saved), (12, 10));
    let case = cases
        .iter()
        .find(|case| case["Name"] == "old-consumable")
        .unwrap();
    install(&mut sql, &case["Before"]);
    let before = store.account_snapshot(owner).unwrap();
    let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
    let gate = Arc::new(Barrier::new(3));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let (store, before, gate) = (store.clone(), before.clone(), gate.clone());
        let id = input.id;
        let now = case["Now"].as_i64().unwrap();
        threads.push(std::thread::spawn(move || {
            let row = before.characters.iter().find(|row| row.id == id).unwrap();
            let plan = plan_stage(&before, row, SelectionStage::MythLight, now).unwrap();
            gate.wait();
            store.save_selection_stage(&before, &plan)
        }));
    }
    gate.wait();
    let results: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    checkpoint(&mut sql, &case["After"]);
    println!(
        "RUST_MYTH_LIGHT_REPAIR_FD72_SQL_PASS cases=18 attempted=12 saved=10 concurrent_winners=1"
    );
}
#[test]
#[ignore = "actual Source SelectedActorProfile for original, empty and nonstarter equipment; pure actor bytes only"]
fn actual_fd72_selected_equipment_actor_source() {
    let data = std::fs::read(std::env::var("CSHARP_MYTH_LIGHT_FD72_SOURCE_JSON").unwrap()).unwrap();
    assert!(data.len() <= 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(source["RepairOnly"], true);
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let profiles = source["SelectedProfiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 3);
    for profile in profiles {
        let row: CharacterRecord = serde_json::from_value(profile["Row"].clone()).unwrap();
        let context = dof100_native_host::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: profile["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: false,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let now = source["Repairs"][0]["Now"].as_i64().unwrap();
        let actual =
            dof100_native_host::entry_actor::selected_equipment_actor(&row, &context, now).unwrap();
        assert_eq!(
            actual,
            decode(&profile["Body"]),
            "entire original selected equipment profile"
        );
        let old =
            dof100_native_host::entry_actor::detailed_actor(&row, &context, false, now).unwrap();
        if profile["Name"] == "empty-equipment" {
            assert_eq!(actual, old);
        } else {
            assert_eq!(
                actual.len() - old.len(),
                row.state().unwrap()["equipment"].as_array().unwrap().len() * 115
            );
        }
    }
    println!("RUST_SELECTED_EQUIPMENT_FD72_PASS cases=3");
}
