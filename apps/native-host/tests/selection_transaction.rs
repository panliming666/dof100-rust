use dof100_native_host::{
    selection_switch::{SelectionStage, plan_stage},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;

fn stage(name: &str) -> SelectionStage {
    match name {
        "Starter" => SelectionStage::Starter,
        "Level" => SelectionStage::LevelDirect,
        "Growth" => SelectionStage::Growth,
        "Guide" => SelectionStage::Guide,
        "AcceptedAppend" => SelectionStage::AcceptedAppend,
        "AcceptedRetain" => SelectionStage::AcceptedRetain,
        "Perks" => SelectionStage::Perks,
        "Avatar" => SelectionStage::Avatar,
        "DailyFatigue" => SelectionStage::DailyFatigue,
        "LegacyFragments" => SelectionStage::LegacyFragments,
        "DenseOre" => SelectionStage::DenseOre,
        "Medals" => SelectionStage::Medals,
        "SharedQuests" => SelectionStage::SharedQuests,
        "Mail" => SelectionStage::MailMarker,
        _ => SelectionStage::Hunt(name.strip_prefix("Hunt:").unwrap().parse().unwrap()),
    }
}
fn same(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    let mut metadata = expected.clone();
    metadata.state_json = actual.state_json.clone();
    assert_eq!(actual, &metadata);
}
fn import(sql: &mut Conn, snapshot: &NativeAccountSnapshot) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",params!{"id"=>&snapshot.account.id,"row"=>serde_json::to_string(&snapshot.account).unwrap()}).unwrap();
    let mut foreign = snapshot.account.clone();
    foreign.id = "selection_stage_foreign".to_owned();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,1,:row)",
        params! {"id"=>&foreign.id,"row"=>serde_json::to_string(&foreign).unwrap()},
    )
    .unwrap();
    let mut other = snapshot.characters[0].clone();
    other.id = 65001;
    other.account_id = foreign.id;
    other.slot = 0;
    other.name = "stage-foreign".to_owned();
    for (ordinal, row) in snapshot
        .characters
        .iter()
        .chain(std::iter::once(&other))
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    sql.query_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',7,'{\"proof\":\"character stage cannot save mailbox\"}'),('selection-other-document',9,'{\"foreign\":[4,3,2,1]}')").unwrap();
}
fn physical(sql: &mut Conn) -> Vec<(u16, String)> {
    sql.query("SELECT character_id,snapshot_json FROM cn100_characters ORDER BY character_id")
        .unwrap()
}
fn docs(sql: &mut Conn) -> Vec<(String, i64, String)> {
    sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap()
}
fn owner(store: &NativeMysqlStore, expected: &Value, account: &str) {
    let actual = store.characters(account).unwrap();
    let expected: Vec<CharacterRecord> = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(&expected) {
        same(actual, expected);
    }
}

#[test]
#[ignore = "actual original selection save revisions, siblings, SQL rollback and no-read skip; GitHub Actions only"]
fn actual_csharp_selection_stage_sql_revisions_siblings_rollback_and_zero_read() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["SelectionMutations"]["Stages"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let database = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_rest_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(e) => panic!("selection SQL schema {e}"),
    };
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let (mut attempted, mut skipped, mut no_read, mut fault_proof) = (0, 0, false, false);
    for case in cases {
        let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
        for phase in case["Phases"].as_array().unwrap() {
            let name = phase["Name"].as_str().unwrap();
            if name == "AdventureLogin" {
                continue;
            }
            let before: CharacterRecord = serde_json::from_value(phase["Before"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: phase["RevisionBefore"].as_i64().unwrap(),
                account: account.clone(),
                characters: serde_json::from_value(phase["PhysicalRosterBefore"].clone()).unwrap(),
                globals: phase["GlobalsBefore"].clone(),
            };
            import(&mut sql, &snapshot);
            let plan = plan_stage(
                &snapshot,
                &before,
                stage(name),
                case["Now"].as_i64().unwrap(),
            )
            .unwrap();
            assert_eq!(
                plan.attempted,
                phase["SqlCommits"].as_i64().unwrap() == 1,
                "actual source attempted save {name}"
            );
            let original = physical(&mut sql);
            let documents = docs(&mut sql);
            if !plan.attempted && !no_read {
                sql.query_drop("RENAME TABLE cn100_world TO cn100_world_selection_hold")
                    .unwrap();
                let result = store.save_selection_stage(&snapshot, &plan);
                sql.query_drop("RENAME TABLE cn100_world_selection_hold TO cn100_world")
                    .unwrap();
                let result = result.unwrap();
                assert!(!result.attempted && result.serialized_rows.is_empty());
                no_read = true;
            }
            if plan.attempted && plan.next != plan.before && !fault_proof {
                for target in ["world", "characters"] {
                    sql.query_drop(format!("CREATE TRIGGER selection_save_fault BEFORE UPDATE ON cn100_{target} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='selection stage actual rejected save'")).unwrap();
                    assert!(matches!(
                        store.save_selection_stage(&snapshot, &plan),
                        Err(StoreError::Unavailable)
                    ));
                    sql.query_drop("DROP TRIGGER selection_save_fault").unwrap();
                    assert_eq!(physical(&mut sql), original, "entire stage rollback");
                    assert_eq!(store.world_revision().unwrap(), snapshot.revision);
                    assert_eq!(docs(&mut sql), documents);
                }
                sql.query_drop("UPDATE cn100_world SET revision=revision+1 WHERE singleton=1")
                    .unwrap();
                assert!(matches!(
                    store.save_selection_stage(&snapshot, &plan),
                    Err(StoreError::RevisionConflict)
                ));
                assert_eq!(physical(&mut sql), original);
                sql.exec_drop(
                    "UPDATE cn100_world SET revision=:revision WHERE singleton=1",
                    params! {"revision"=>snapshot.revision},
                )
                .unwrap();
                fault_proof = true;
            }
            let result = store.save_selection_stage(&snapshot, &plan).unwrap();
            assert_eq!(
                result.snapshot.revision,
                phase["RevisionAfter"].as_i64().unwrap(),
                "one original SQL save {name}"
            );
            same(
                &result.character,
                &serde_json::from_value(phase["After"].clone()).unwrap(),
            );
            owner(&store, &phase["PhysicalRosterAfter"], &account.id);
            assert_eq!(store.world_globals().unwrap(), phase["GlobalsAfter"]);
            assert_eq!(docs(&mut sql), documents);
            assert_eq!(
                physical(&mut sql).iter().find(|(id, _)| *id == 65001),
                original.iter().find(|(id, _)| *id == 65001)
            );
            if plan.attempted {
                attempted += 1;
            } else {
                assert_eq!(physical(&mut sql), original);
                skipped += 1;
            }
        }
    }
    let shapes = source["Game"]["SelectionFixedShape"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(shapes.len(), 8);
    let mut sibling_normalized = 0;
    for case in shapes {
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 100,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
            globals: case["Globals"].clone(),
        };
        import(&mut sql, &snapshot);
        let plan = plan_stage(
            &snapshot,
            &before,
            SelectionStage::MailMarker,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert!(plan.attempted);
        let documents = docs(&mut sql);
        let result = store.save_selection_stage(&snapshot, &plan).unwrap();
        same(
            &result.character,
            &serde_json::from_value(case["After"].clone()).unwrap(),
        );
        let peer: CharacterRecord = serde_json::from_value(case["PeerAfter"].clone()).unwrap();
        same(
            &store
                .characters(&snapshot.account.id)
                .unwrap()
                .into_iter()
                .find(|r| r.id == peer.id)
                .unwrap(),
            &peer,
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        assert_eq!(docs(&mut sql), documents);
        if case["FixedCount"].as_i64().unwrap() > 0 {
            assert!(result.serialized_rows.contains(&peer.id));
            sibling_normalized += 1;
        }
    }
    let stable = source["Game"]["SelectionFixedShape"]["StablePeers"]
        .as_array()
        .unwrap();
    assert_eq!(stable.len(), 4);
    for case in stable {
        assert_eq!(case["UpdateTriggerProtected"], true);
        let snapshot = NativeAccountSnapshot {
            revision: 100,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
            globals: case["Globals"].clone(),
        };
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        for (ordinal, account) in case["Accounts"].as_array().unwrap().iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"row"=>account.to_string()}).unwrap();
        }
        for (ordinal, value) in case["AllCharacters"].as_array().unwrap().iter().enumerate() {
            let row: CharacterRecord = serde_json::from_value(value.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(&row).unwrap()}).unwrap();
        }
        sql.exec_drop(
            "UPDATE cn100_world SET revision=100,globals_json=:globals WHERE singleton=1",
            params! {"globals"=>snapshot.globals.to_string()},
        )
        .unwrap();
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let peer: CharacterRecord = serde_json::from_value(case["PeerBefore"].clone()).unwrap();
        let foreign: CharacterRecord =
            serde_json::from_value(case["ForeignBefore"].clone()).unwrap();
        sql.query_drop(format!("CREATE TRIGGER selection_stable_peer_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id IN ({},{}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='canonical Source peers must receive no UPDATE'; END IF; END",peer.id,foreign.id)).unwrap();
        let plan = plan_stage(
            &snapshot,
            &before,
            SelectionStage::MailMarker,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        let result = store.save_selection_stage(&snapshot, &plan);
        sql.query_drop("DROP TRIGGER selection_stable_peer_fault")
            .unwrap();
        let result = result.unwrap();
        assert!(
            !result.serialized_rows.contains(&peer.id)
                && !result.serialized_rows.contains(&foreign.id)
        );
        same(
            &result.character,
            &serde_json::from_value(case["After"].clone()).unwrap(),
        );
        for row in [peer, foreign] {
            let actual = store
                .characters(&row.account_id)
                .unwrap()
                .into_iter()
                .find(|value| value.id == row.id)
                .unwrap();
            assert_eq!(
                actual, row,
                "full raw canonical peer bytes remain unchanged under a real UPDATE rejection trigger"
            );
        }
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
    }
    assert!(attempted >= 25 && skipped >= 100 && no_read && fault_proof);
    assert_eq!(sibling_normalized, 4);
    println!(
        "NATIVE_SELECTION_STAGE_TRANSACTION_PASS families=16 stages-saved={attempted} source-skipped={skipped} skipped-without-world-table=true one-world-revision-per-save=source role-world-fault=rollback stale-world=reject fixed-shapes=8 siblings-normalized=4 stable-peers=4 actual-peer-UPDATE-trigger=untouched no-sibling-switch-prune=true documents=unchanged"
    );
}
