use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    tutorial_flags::{TutorialContext, plan143},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name =
        std::env::var("RUST_TUTORIAL_TEST_DATABASE").expect("isolated tutorial schema in Actions");
    assert!(
        name.strip_prefix("dnf100_tutorial_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn context(case: &Value) -> TutorialContext<'_> {
    TutorialContext {
        phase: case["Phase"].as_str().unwrap(),
        current_player: case["Current"].as_bool().unwrap(),
        dungeon: case["Dungeon"].as_u64().unwrap() as u32,
        room: case["Room"].as_i64().unwrap() as i32,
    }
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    assert_eq!(
        (
            actual.id,
            &actual.account_id,
            actual.slot,
            &actual.name,
            actual.level,
            actual.job,
            actual.favorite_slot,
            &actual.other
        ),
        (
            expected.id,
            &expected.account_id,
            expected.slot,
            &expected.name,
            expected.level,
            expected.job,
            expected.favorite_slot,
            &expected.other
        )
    );
}
fn packets(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        let sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
        assert_eq!(
            encode_native_server_packet(
                MessageKey {
                    class: actual.class,
                    opcode: actual.opcode
                },
                sequence,
                &actual.body,
                actual.compressed
            )
            .unwrap(),
            expected
        );
    }
}
#[derive(Debug, PartialEq)]
struct Image {
    world: (i64, String),
    accounts: Vec<(String, i32, String)>,
    characters: Vec<(u16, String, u16, String, i32, String)>,
    documents: Vec<(String, i64, String)>,
}
fn image(sql: &mut Conn) -> Image {
    Image{world:sql.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1").unwrap().unwrap(),accounts:sql.query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY account_id").unwrap(),characters:sql.query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY character_id").unwrap(),documents:sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap()}
}
fn import(
    sql: &mut Conn,
    account: &AccountRecord,
    row: &CharacterRecord,
    globals: &Value,
    revision: i64,
) -> (CharacterRecord, CharacterRecord) {
    sql.query_drop("DELETE FROM cn100_documents").unwrap();
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "tutorial_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut peer = row.clone();
    peer.id = 60000;
    peer.slot = 40;
    peer.name = "tutorial-peer".to_owned();
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "tutorial-foreign".to_owned();
    for (ordinal, character) in [row, &peer, &foreign].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:record)",params!{"id"=>character.id,"account"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(character).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>globals.to_string()},
    )
    .unwrap();
    for (key, payload) in [
        (
            "auction-mailbox",
            json!({"proof":"tutorial command must preserve mailbox"}),
        ),
        ("tutorial-unrelated-document", json!({"proof":[1,2,3]})),
    ] {
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,7,:payload)",
            params! {"key"=>key,"payload"=>payload.to_string()},
        )
        .unwrap();
    }
    (peer, foreign)
}
fn no_update_triggers(sql: &mut Conn, enable: bool) {
    if enable {
        sql.query_drop("CREATE TRIGGER tutorial_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER tutorial_noop_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='no-op must not update character'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER tutorial_noop_world").unwrap();
        sql.query_drop("DROP TRIGGER tutorial_noop_character")
            .unwrap();
    }
}

#[test]
#[ignore = "actual source C143 plans against isolated MySQL, rollback triggers and durable records; GitHub Actions only"]
fn actual_csharp_tutorial_commands_commit_noop_and_rollback() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let source = &source["Game"]["TutorialFlags"];
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let mut sql = sql();
    let mut profiles = 0;
    let mut selected_commands = 0;
    let mut unselected = 0;
    let mut noops = 0;
    let mut stale_checked = false;
    let mut rejected_setups = std::collections::BTreeSet::new();
    let mut rejected_commands = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let (peer, foreign) = import(
            &mut sql,
            &account,
            &row,
            &case["Globals"],
            100 + index as i64,
        );
        let snapshot = store.account_snapshot(&row.account_id).unwrap();
        assert_eq!(snapshot.globals, case["Globals"]);
        same_row(
            snapshot.characters.iter().find(|r| r.id == row.id).unwrap(),
            &row,
        );
        same_row(
            snapshot
                .characters
                .iter()
                .find(|r| r.id == peer.id)
                .unwrap(),
            &peer,
        );
        same_row(&store.characters(&foreign.account_id).unwrap()[0], &foreign);
        profiles += 1;
    }
    assert_eq!(profiles, 16);
    let cases = source["CommandCases"].as_array().unwrap();
    assert_eq!(cases.len(), 52);
    for (index, case) in cases.iter().enumerate() {
        if !case["SetupCommitted"].as_bool().unwrap() {
            assert_eq!(case["SetupAttempted"], true);
            assert_eq!(case["SetupRejected"], true);
            let candidate: CharacterRecord =
                serde_json::from_value(case["SetupCandidate"].clone()).unwrap();
            let physical_before: CharacterRecord =
                serde_json::from_value(case["PhysicalBefore"].clone()).unwrap();
            let physical_after: CharacterRecord =
                serde_json::from_value(case["PhysicalAfter"].clone()).unwrap();
            same_row(&physical_before, &physical_after);
            assert_ne!(candidate.state().unwrap(), physical_before.state().unwrap());
            assert_eq!(case["Globals"], case["After"]);
            // The original setup returned null. Keep this candidate in the
            // 52-case dispatcher test, but never invent a successful SQL import.
            rejected_setups.insert(case["Name"].as_str().unwrap().to_owned());
            rejected_commands += 1;
            continue;
        }
        let selected: Option<CharacterRecord> =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        let fallback: CharacterRecord =
            serde_json::from_value(source["Cases"][0]["Row"].clone()).unwrap();
        let row = selected.as_ref().unwrap_or(&fallback);
        let revision = 1000 + index as i64;
        let (peer, foreign) = import(&mut sql, &account, row, &case["Globals"], revision);
        let before = image(&mut sql);
        let ctx = context(case);
        let body = decode(&case["Body"]);
        let now = case["Now"].as_i64().unwrap();
        if selected.is_none() {
            let snapshot = store.account_snapshot(&row.account_id).unwrap();
            let plan = plan143(&snapshot, None, &body, now, ctx).unwrap();
            assert!(!plan.changed && plan.character.is_none());
            assert_eq!(plan.globals, case["After"]);
            packets(&plan.packets, &case["Frames"]);
            assert_eq!(
                image(&mut sql),
                before,
                "unselected C143 does not touch the database"
            );
            unselected += 1;
            continue;
        }
        let expected: CharacterRecord = serde_json::from_value(case["AfterRow"].clone()).unwrap();
        let changed =
            row.state().unwrap() != expected.state().unwrap() || case["Globals"] != case["After"];
        if !changed {
            no_update_triggers(&mut sql, true);
        }
        let prepared = store.prepare_tutorial_flags(row, &body, now, &ctx).unwrap();
        if !changed {
            no_update_triggers(&mut sql, false);
            noops += 1;
        }
        same_row(&prepared.character, &expected);
        assert_eq!(prepared.snapshot.globals, case["After"]);
        assert_eq!(prepared.snapshot.revision, revision + i64::from(changed));
        packets(&prepared.packets, &case["Frames"]);
        let persisted = store.characters(&row.account_id).unwrap();
        same_row(
            persisted.iter().find(|r| r.id == row.id).unwrap(),
            &expected,
        );
        same_row(persisted.iter().find(|r| r.id == peer.id).unwrap(), &peer);
        same_row(&store.characters(&foreign.account_id).unwrap()[0], &foreign);
        assert_eq!(store.world_globals().unwrap(), case["After"]);
        assert_eq!(
            store.world_revision().unwrap(),
            revision + i64::from(changed)
        );
        let after = image(&mut sql);
        assert_eq!(after.accounts, before.accounts);
        assert_eq!(after.documents, before.documents);
        if !changed {
            assert_eq!(
                after, before,
                "repeat or rejected C143 is a strict no-write"
            );
        }
        if !stale_checked && row.state().unwrap() != expected.state().unwrap() {
            let before = image(&mut sql);
            assert!(matches!(
                store.prepare_tutorial_flags(row, &body, now, &ctx),
                Err(StoreError::RevisionConflict)
            ));
            assert_eq!(
                image(&mut sql),
                before,
                "stale character cannot replay a C143 write"
            );
            stale_checked = true;
        }
        selected_commands += 1;
    }
    assert_eq!(selected_commands + rejected_commands, 50);
    assert_eq!(unselected, 2);
    assert_eq!(
        json!(rejected_setups.iter().collect::<Vec<_>>()),
        source["RejectedSetupNames"]
    );
    assert!(noops >= 15 && stale_checked);
    let mut rollback_kinds = Vec::new();
    for kind in ["potion", "scope1"] {
        let case = cases
            .iter()
            .find(|case| {
                let body = decode(&case["Body"]);
                if kind == "potion" {
                    case["Name"] == "potion-8" && case["Selected"] != case["AfterRow"]
                } else {
                    body.len() == 6 && body[0] == 1 && case["Globals"] != case["After"]
                }
            })
            .unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let (peer, foreign) = import(&mut sql, &account, &row, &case["Globals"], 4000);
        let before = image(&mut sql);
        let body = decode(&case["Body"]);
        let ctx = context(case);
        let now = case["Now"].as_i64().unwrap();
        sql.query_drop("CREATE TRIGGER reject_tutorial_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected tutorial transaction rollback'").unwrap();
        assert!(matches!(
            store.prepare_tutorial_flags(&row, &body, now, &ctx),
            Err(StoreError::Unavailable)
        ));
        sql.query_drop("DROP TRIGGER reject_tutorial_world")
            .unwrap();
        assert_eq!(
            image(&mut sql),
            before,
            "role receipt and world update roll back together for {kind}"
        );
        let prepared = store
            .prepare_tutorial_flags(&row, &body, now, &ctx)
            .unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["AfterRow"].clone()).unwrap();
        same_row(&prepared.character, &expected);
        assert_eq!(prepared.snapshot.globals, case["After"]);
        assert_eq!(prepared.snapshot.revision, 4001);
        packets(&prepared.packets, &case["Frames"]);
        let snapshot = store.account_snapshot(&row.account_id).unwrap();
        same_row(
            snapshot.characters.iter().find(|r| r.id == row.id).unwrap(),
            &expected,
        );
        same_row(
            snapshot
                .characters
                .iter()
                .find(|r| r.id == peer.id)
                .unwrap(),
            &peer,
        );
        same_row(&store.characters(&foreign.account_id).unwrap()[0], &foreign);
        assert_eq!(image(&mut sql).documents, before.documents);
        rollback_kinds.push(kind);
    }
    assert_eq!(rollback_kinds, ["potion", "scope1"]);
    println!(
        "NATIVE_TUTORIAL_FLAGS_TRANSACTION_PASS profiles=16 selected={selected_commands} unselected=2 setup-rejected={rejected_commands} setup-names={} noops={noops} rollback=potion,scope1 retries=2 stale=reject peers=preserved documents=preserved",
        rejected_setups.into_iter().collect::<Vec<_>>().join(",")
    );
}
