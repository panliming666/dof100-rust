use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    personal_cargo_swap,
    selection_session::RequestedRoster,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::sync::{Arc, Barrier};

fn fixture() -> Value {
    let path = std::env::var("CSHARP_PERSONAL_CARGO_SWAP_SOURCE_JSON").unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let fixture: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        fixture["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 27);
    fixture
}

fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

fn same_row(actual: &CharacterRecord, expected: &Value, label: &str) {
    let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "{label} state"
    );
    let mut actual = actual.clone();
    actual.state_json = expected.state_json.clone();
    assert_eq!(actual, expected, "{label} metadata");
}

fn same_packets(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "complete source frame count");
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = bytes(expected);
        assert!(expected.len() >= 16);
        assert_eq!(
            usize::try_from(u32::from_le_bytes(expected[3..7].try_into().unwrap())).unwrap(),
            expected.len()
        );
        assert_eq!(actual.class, expected[0]);
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert!(!actual.compressed);
        assert_eq!(actual.body, expected[16..], "complete source packet body");
    }
}

#[test]
#[ignore = "actual C# c1a8d2be personal-cargo swap source; GitHub Actions only"]
fn actual_csharp_personal_cargo_swap_plan_and_metadata() {
    let source = fixture();
    let mut saves = 0;
    let mut malformed_setups = Vec::new();
    for case in source["Cases"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let body = bytes(&case["Body"]);
        let request = personal_cargo_swap::parse_request(&body).unwrap();
        let plan = personal_cargo_swap::plan(&row, request, case["Now"].as_i64().unwrap()).unwrap();
        if !case["SetupCommitted"].as_bool().unwrap() {
            malformed_setups.push(case["Name"].as_str().unwrap());
            assert!(!case["RawMatchesCurrent"].as_bool().unwrap());
            assert!(plan.is_none());
        }
        let frames = case["Frames"].as_array().unwrap();
        let success = bytes(&frames[0])[16] == 1;
        if success {
            saves += 1;
            same_row(
                &plan.unwrap(),
                &case["SelectedAfter"],
                case["Name"].as_str().unwrap(),
            );
            assert_eq!(frames.len(), 2);
            assert_eq!(
                case["After"]["Revision"].as_i64().unwrap(),
                case["Before"]["Revision"].as_i64().unwrap() + 1
            );
        } else if !case["Fault"].as_bool().unwrap()
            && case["Phase"] == "Town"
            && case["RawMatchesCurrent"].as_bool().unwrap()
            && case["SelectedFixedRevision"] == case["CurrentFixedRevision"]
        {
            assert!(plan.is_none(), "source rejection {}", case["Name"]);
        }
        let mut truncated = body.clone();
        truncated.pop();
        assert!(personal_cargo_swap::parse_request(&truncated).is_none());
        let mut other_route = body;
        other_route[11] = 0;
        assert!(personal_cargo_swap::parse_request(&other_route).is_none());
    }
    assert_eq!(malformed_setups, ["all-lock-map"]);
    assert_eq!(saves, 11);
    let stale = source["Cases"].as_array().unwrap().last().unwrap();
    assert_eq!(stale["Name"], "stale-fixed-version");
    assert!(stale["RawMatchesCurrent"].as_bool().unwrap());
    assert_ne!(
        stale["SelectedFixedRevision"],
        stale["CurrentFixedRevision"]
    );
    println!("RUST_PERSONAL_CARGO_SWAP_SOURCE_PASS cases=27");
}

fn install(sql: &mut Conn, source: &Value, checkpoint: &Value) {
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let account = &source["Account"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, key) in ["Role", "Sibling"].into_iter().enumerate() {
        let raw = &checkpoint[key];
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}

fn checkpoint(store: &NativeMysqlStore, owner: &str, expected: &Value) {
    let actual = store.account_snapshot(owner).unwrap();
    assert_eq!(actual.revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        actual.globals, expected["Globals"],
        "all source world fields"
    );
    for (slot, key) in [(0, "Role"), (1, "Sibling")] {
        same_row(
            actual.characters.iter().find(|r| r.slot == slot).unwrap(),
            &expected[key],
            key,
        );
    }
}

#[test]
#[ignore = "actual C# swap and isolated MySQL persistence, rollback and concurrent stale requests; Actions only"]
fn actual_csharp_personal_cargo_swap_sql_failures_retries_and_concurrency() {
    let source = fixture();
    let database = std::env::var("RUST_PERSONAL_CARGO_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_personal_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_PERSONAL_CARGO_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
    let owner = source["Account"]["Id"].as_str().unwrap();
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
    let mut commands = 0;
    for case in source["Cases"].as_array().unwrap() {
        println!(
            "PERSONAL_CARGO_SWAP_CASE {}",
            case["Name"].as_str().unwrap()
        );
        install(&mut sql, &source, &case["Before"]);
        let body = bytes(&case["Body"]);
        let request = personal_cargo_swap::parse_request(&body).unwrap();
        let mut selected: CharacterRecord =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        let snapshot = store.account_snapshot(owner).unwrap();
        let physical = snapshot
            .characters
            .iter()
            .find(|r| r.id == selected.id)
            .unwrap();
        let mut requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
        assert_eq!(
            requested.fixed_revision,
            case["CurrentFixedRevision"].as_i64()
        );
        requested.fixed_revision = case["SelectedFixedRevision"].as_i64();
        if case["Name"] == "positive-fixed-pool" {
            // Adapt only the source-proven current positive temporary view;
            // stale and zero-pool strings remain exact original inputs.
            assert!(case["RawMatchesCurrent"].as_bool().unwrap());
            let snapshot = store.account_snapshot(owner).unwrap();
            let physical = snapshot
                .characters
                .iter()
                .find(|r| r.id == selected.id)
                .unwrap();
            selected =
                dof100_native_host::selection_switch::source_selected_runtime(&snapshot, physical)
                    .unwrap();
            same_row(
                &selected,
                &case["Selected"],
                "positive source-selected view",
            );
        }
        if case["Fault"].as_bool().unwrap() {
            let table = case["FaultTable"].as_str().unwrap();
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            sql.query_drop(format!("CREATE TRIGGER cargo_swap_fault BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo swap rollback fixture'")).unwrap();
        }
        let result = personal_cargo_swap::execute(
            &store,
            Some(&selected),
            Some(&requested),
            case["Phase"].as_str().unwrap(),
            true,
            request,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER cargo_swap_fault").unwrap();
        }
        same_packets(&result.packets, &case["Frames"]);
        if let Some(prepared) = result.prepared {
            same_row(
                &prepared.character,
                &case["After"]["Role"],
                "physical host adoption",
            );
            selected = dof100_native_host::selection_switch::source_selected_runtime(
                &prepared.snapshot,
                &prepared.character,
            )
            .unwrap();
        }
        same_row(&selected, &case["SelectedAfter"], "returned Selected");
        checkpoint(&store, owner, &case["After"]);
        let repeated = personal_cargo_swap::execute(
            &store,
            Some(&selected),
            Some(&requested),
            case["Phase"].as_str().unwrap(),
            true,
            request,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        same_packets(&repeated.packets, &case["RepeatFrames"]);
        checkpoint(&store, owner, &case["RepeatedAfter"]);
        commands += 2;
    }
    let case = &source["Cases"][0];
    install(&mut sql, &source, &case["Before"]);
    let selected: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
    let snapshot = store.account_snapshot(owner).unwrap();
    let requested = RequestedRoster::from_physical(&snapshot, &snapshot.characters[0]).unwrap();
    let request = personal_cargo_swap::parse_request(&bytes(&case["Body"])).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let store = store.clone();
        let selected = selected.clone();
        let requested = requested.clone();
        let barrier = barrier.clone();
        let now = case["Now"].as_i64().unwrap();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            personal_cargo_swap::execute(
                &store,
                Some(&selected),
                Some(&requested),
                "Town",
                true,
                request,
                now,
            )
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
    checkpoint(&store, owner, &case["After"]);
    let before = store.world_revision().unwrap();
    for selected in [None, Some(&selected)] {
        let rejected = personal_cargo_swap::execute(
            &store,
            selected,
            Some(&requested),
            "Town",
            false,
            request,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert!(rejected.prepared.is_none());
        assert_eq!(rejected.packets.len(), 1);
        assert_eq!(rejected.packets[0].body[0], 0);
    }
    assert_eq!(store.world_revision().unwrap(), before);
    assert_eq!(commands, 54);
    println!("RUST_PERSONAL_CARGO_SWAP_SQL_SOURCE_PASS commands=54 concurrent_winners=1");
}
