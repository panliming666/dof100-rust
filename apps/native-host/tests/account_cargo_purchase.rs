use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    account_cargo_purchase,
    selection_session::RequestedRoster,
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::sync::{Arc, Barrier};

fn fixture() -> Value {
    let path = std::env::var("CSHARP_ACCOUNT_CARGO_PURCHASE_SOURCE_JSON").unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Entry"], "GameServer.BuyAccountCargoAsync");
    assert_eq!(source["Cases"].as_array().unwrap().len(), 36);
    assert_eq!(source["Offers"].as_array().unwrap().len(), 27);
    source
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

fn install(sql: &mut Conn, source: &Value, checkpoint: &Value) {
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let account = &source["Account"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    let foreign = &source["ForeignAccount"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,1,:json)",
        params! {"id"=>foreign["Id"].as_str().unwrap(),"json"=>foreign.to_string()},
    )
    .unwrap();
    for (ordinal, key) in ["Role", "Sibling", "Foreign"].into_iter().enumerate() {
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
    let foreign: CharacterRecord = serde_json::from_value(expected["Foreign"].clone()).unwrap();
    same_row(
        &store.characters(&foreign.account_id).unwrap()[0],
        &expected["Foreign"],
        "foreign isolation",
    );
}

fn snapshot(source: &Value, case: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: case["Before"]["Revision"].as_i64().unwrap(),
        globals: case["Before"]["Globals"].clone(),
        account: serde_json::from_value::<AccountRecord>(source["Account"].clone()).unwrap(),
        characters: ["Role", "Sibling"]
            .into_iter()
            .map(|key| serde_json::from_value(case["Before"][key].clone()).unwrap())
            .collect(),
    }
}

#[test]
#[ignore = "C# c1 original BuyAccountCargoAsync and 27 catalog stages; Actions only"]
fn actual_csharp_account_cargo_purchase_catalog_and_plan() {
    let source = fixture();
    for entry in source["Offers"].as_array().unwrap() {
        let offer =
            account_cargo_purchase::offer(entry["Product"].as_u64().unwrap() as u32).unwrap();
        assert_eq!(offer.before, entry["Before"].as_i64().unwrap());
        assert_eq!(offer.after, entry["After"].as_i64().unwrap());
        assert_eq!(offer.price, entry["Offer"]["Cera"].as_i64().unwrap());
        assert!(offer.price > 0);
    }
    let mut successes = 0;
    for case in source["Cases"].as_array().unwrap() {
        let snapshot = snapshot(&source, case);
        let row = &snapshot.characters[0];
        let body = bytes(&case["Body"]);
        let request = account_cargo_purchase::parse_request(&body).unwrap();
        let plan =
            account_cargo_purchase::plan(&snapshot, row, request, case["Now"].as_i64().unwrap())
                .unwrap();
        let frames = case["Frames"].as_array().unwrap();
        let success = bytes(&frames[0])[16] == 1;
        if success {
            successes += 1;
            let mut plan = plan.unwrap();
            same_row(
                &plan.character,
                &case["After"]["Role"],
                "planned physical role",
            );
            let amount = plan.character.state().unwrap()["cera"].clone();
            plan.globals["AccountCera"][&snapshot.account.id] = amount;
            assert_eq!(
                plan.globals, case["After"]["Globals"],
                "all source world fields"
            );
            assert_eq!(frames.len(), 3);
            assert_eq!(
                &bytes(&frames[0])[26..34],
                &[0; 8],
                "new source zero cart indices"
            );
        } else if case["Phase"] == "Town"
            && case["RawMatchesCurrent"].as_bool().unwrap()
            && !case["Fault"].as_bool().unwrap()
            && case["SelectedFixedRevision"] == case["CurrentFixedRevision"]
        {
            assert!(plan.is_none(), "source rejection {}", case["Name"]);
        }
        let mut foreign = body;
        foreign[1] = 1;
        assert!(account_cargo_purchase::parse_request(&foreign).is_none());
    }
    assert_eq!(successes, 27);
    let last = source["Cases"].as_array().unwrap().last().unwrap();
    let empty_wallet: CharacterRecord =
        serde_json::from_value(last["After"]["Role"].clone()).unwrap();
    assert_eq!(empty_wallet.state().unwrap()["cera"], 0);
    let stale_fixed = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "stale-fixed-version")
        .unwrap();
    assert!(stale_fixed["RawMatchesCurrent"].as_bool().unwrap());
    assert_ne!(
        stale_fixed["SelectedFixedRevision"],
        stale_fixed["CurrentFixedRevision"]
    );
    assert!(account_cargo_purchase::offer(0).is_none());
    println!("RUST_ACCOUNT_CARGO_PURCHASE_SOURCE_PASS cases=36 offers=27");
}

#[test]
#[ignore = "isolated MySQL account cargo/cera common transaction, original service response and retries; Actions only"]
fn actual_csharp_account_cargo_purchase_atomic_wallet_capacity_and_retries() {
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
            "ACCOUNT_CARGO_PURCHASE_CASE {}",
            case["Name"].as_str().unwrap()
        );
        install(&mut sql, &source, &case["Before"]);
        let snapshot = store.account_snapshot(owner).unwrap();
        let physical = &snapshot.characters[0];
        let mut requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
        assert_eq!(
            requested.fixed_revision,
            case["CurrentFixedRevision"].as_i64()
        );
        requested.fixed_revision = case["SelectedFixedRevision"].as_i64();
        let mut selected: CharacterRecord =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        if case["RawMatchesCurrent"].as_bool().unwrap() {
            selected =
                dof100_native_host::selection_switch::source_selected_runtime(&snapshot, physical)
                    .unwrap();
            same_row(&selected, &case["Selected"], "current selected runtime");
        }
        let request = account_cargo_purchase::parse_request(&bytes(&case["Body"])).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let phase = case["Phase"].as_str().unwrap();
        if case["Fault"].as_bool().unwrap() {
            let table = case["FaultTable"].as_str().unwrap();
            assert!(matches!(table, "cn100_characters" | "cn100_world"));
            sql.query_drop(format!("CREATE TRIGGER account_cargo_purchase_fault BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='account cargo purchase rollback fixture'")).unwrap();
        }
        let result = account_cargo_purchase::execute(
            &store,
            Some(&selected),
            Some(&requested),
            phase,
            true,
            request,
            now,
        )
        .unwrap();
        same_packets(&result.packets, &case["Frames"]);
        if let Some(saved) = result.prepared {
            same_row(
                &saved.character,
                &case["After"]["Role"],
                "physical host adoption",
            );
            selected = dof100_native_host::selection_switch::source_selected_runtime(
                &saved.snapshot,
                &saved.character,
            )
            .unwrap();
        }
        same_row(
            &selected,
            &case["SelectedAfter"],
            "service returned Selected",
        );
        checkpoint(&store, owner, &case["After"]);
        let repeated = account_cargo_purchase::execute(
            &store,
            Some(&selected),
            Some(&requested),
            phase,
            true,
            request,
            now,
        )
        .unwrap();
        same_packets(&repeated.packets, &case["RepeatFrames"]);
        checkpoint(&store, owner, &case["RepeatedAfter"]);
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER account_cargo_purchase_fault")
                .unwrap();
        }
        commands += 2;
    }
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "stage-00")
        .unwrap();
    install(&mut sql, &source, &case["Before"]);
    let snapshot = store.account_snapshot(owner).unwrap();
    let physical = &snapshot.characters[0];
    let requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
    let selected = requested.row.clone();
    let request = account_cargo_purchase::parse_request(&bytes(&case["Body"])).unwrap();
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
            account_cargo_purchase::execute(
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
    assert_eq!(commands, 72);
    println!("RUST_ACCOUNT_CARGO_PURCHASE_SQL_SOURCE_PASS commands=72 concurrent_winners=1");
}

#[test]
#[ignore = "real c1 HTTP/C4/C64 sibling cache adoption and subsequent C4 source witness, Actions only"]
fn actual_csharp_account_cargo_purchase_preserves_sibling_cache() {
    let source = fixture();
    let witnesses = source["RosterWitnesses"].as_array().unwrap();
    assert_eq!(witnesses.len(), 2);
    let reference = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "stage-00")
        .unwrap();
    let reference_ack = reference["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(bytes)
        .find(|frame| frame[0] == 1 && frame[1..3] == 64u16.to_le_bytes())
        .unwrap();
    for (variant, case) in witnesses.iter().enumerate() {
        assert_eq!(case["Variant"], variant);
        assert_eq!(
            case["CachedBefore"], case["CachedAfter"],
            "exact raw/header sibling cache"
        );
        assert_eq!(
            case["CachedFixedBefore"], case["CachedFixedAfter"],
            "hidden sibling credential"
        );
        let row = |key: &str| serde_json::from_value::<CharacterRecord>(case[key].clone()).unwrap();
        let cached = row("CachedAfter");
        let before = row("PhysicalBefore");
        let after = row("PhysicalAfter");
        let fresh = row("FreshBeforeSelect");
        let selected = row("SelectedAfter");
        assert_eq!(cached.id, before.id);
        assert_eq!(cached.level, 60);
        assert_eq!(before.level, 61);
        assert_eq!(after.level, 61);
        assert_eq!(selected.id, before.id);
        assert_eq!(selected.level, 61);
        assert_eq!(cached.state().unwrap()["cera"], 50000);
        assert_eq!(before.state().unwrap()["cera"], 50000);
        assert_eq!(after.state().unwrap()["cera"], 48000);
        assert_eq!(selected.state().unwrap()["cera"], 48000);
        let mut changed = before.state().unwrap();
        changed["cera"] = json!(48000);
        assert_eq!(
            changed,
            after.state().unwrap(),
            "mirror changes only the durable sibling wallet"
        );
        let mut metadata = before.clone();
        metadata.state_json = after.state_json.clone();
        assert_eq!(
            metadata, after,
            "durable sibling header survives wallet mirror"
        );
        let held = |row: &CharacterRecord, item: i64| {
            row.state().unwrap()["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|entry| entry[1].as_i64() == Some(item))
                .map(|entry| entry[2].as_i64().unwrap())
                .sum::<i64>()
        };
        assert_eq!(held(&cached, 6002), 0);
        assert_eq!(held(&fresh, 6002), 7);
        assert_eq!(held(&selected, 6002), 7);
        assert_eq!(held(&fresh, 3033), if variant == 0 { 23 } else { 24 });
        if variant == 1 {
            assert_ne!(case["CachedFixedAfter"], case["FreshFixedBeforeSelect"]);
        }
        assert_eq!(case["SelectedFixedAfter"], case["FreshFixedBeforeSelect"]);
        let owner = case["Owner"].as_str().unwrap();
        assert_eq!(
            case["AfterPurchase"]["Globals"]["AccountCera"][owner],
            48000
        );
        assert_eq!(
            case["AfterPurchase"]["Globals"]["AccountCargoCapacity"][owner],
            16
        );
        assert_eq!(
            case["AfterExternal"]["Revision"].as_i64().unwrap(),
            case["BeforeExternal"]["Revision"].as_i64().unwrap() + 1
        );
        assert_eq!(
            case["AfterPurchase"]["Revision"].as_i64().unwrap(),
            case["BeforePurchase"]["Revision"].as_i64().unwrap() + 1
        );
        let frames: Vec<_> = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(bytes)
            .collect();
        let ack = frames
            .iter()
            .find(|frame| frame[0] == 1 && frame[1..3] == 64u16.to_le_bytes())
            .unwrap();
        assert_eq!(
            &ack[16..],
            &reference_ack[16..],
            "complete original C64 service ACK"
        );
        assert!(
            frames
                .iter()
                .any(|frame| frame[0] == 0 && frame[1..3] == 53u16.to_le_bytes())
        );
        assert!(
            frames
                .iter()
                .any(|frame| frame[0] == 0 && frame[1..3] == 13u16.to_le_bytes())
        );
        assert!(!case["SelectFrames"].as_array().unwrap().is_empty());
    }
    println!("RUST_ACCOUNT_CARGO_ROSTER_SOURCE_PASS cases=2");
}
