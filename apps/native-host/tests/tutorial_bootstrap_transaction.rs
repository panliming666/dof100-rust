use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::{TutorialBootstrapContext, TutorialLocation, plan_bootstrap},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name = std::env::var("RUST_BOOTSTRAP_TEST_DATABASE")
        .expect("isolated tutorial-bootstrap schema in Actions");
    assert!(
        name.strip_prefix("dnf100_bootstrap_rust_")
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
fn context(case: &Value) -> TutorialBootstrapContext<'_> {
    let session = &case["BeforeSession"];
    TutorialBootstrapContext {
        phase: session["Phase"].as_str().unwrap(),
        current_owner: case["CurrentOwner"].as_bool().unwrap(),
        now: case["Now"].as_i64().unwrap(),
        location: TutorialLocation {
            town: session["Town"].as_u64().unwrap() as u32,
            area: session["Area"].as_u64().unwrap() as u32,
            x: session["X"].as_i64().unwrap() as i32,
            y: session["Y"].as_i64().unwrap() as i32,
            direction: session["Dir"].as_u64().unwrap() as u8,
        },
        region: 99,
        channel: 14,
        legacy_room: true,
    }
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
            expected,
            "actual C120/bootstrap frame opcode{}",
            actual.opcode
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
) -> CharacterRecord {
    sql.query_drop("DELETE FROM cn100_documents").unwrap();
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "bootstrap_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "bootstrap-foreign".to_owned();
    // Keep the exact source owner roster: adding an owner peer would alter the
    // native adventure score used by the dynamically generated dungeon profile.
    for (ordinal, character) in [row, &foreign].into_iter().enumerate() {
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
            json!({"proof":"bootstrap does not change mailbox"}),
        ),
        ("bootstrap-unrelated-document", json!({"proof":[3,2,1]})),
    ] {
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,7,:payload)",
            params! {"key"=>key,"payload"=>payload.to_string()},
        )
        .unwrap();
    }
    foreign
}
fn no_update_triggers(sql: &mut Conn, enable: bool) {
    if enable {
        sql.query_drop("CREATE TRIGGER bootstrap_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='bootstrap no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER bootstrap_noop_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='bootstrap no-op must not update character'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER bootstrap_noop_world").unwrap();
        sql.query_drop("DROP TRIGGER bootstrap_noop_character")
            .unwrap();
    }
}

#[test]
#[ignore = "actual C# C120/bootstrap profiles in isolated MySQL with rollback triggers; GitHub Actions only"]
fn actual_csharp_tutorial_bootstrap_commit_and_rollback() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let source = &source["Game"]["TutorialBootstrap"];
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 26);
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let mut sql = sql();
    let mut selected_cases = 0;
    let mut bootstrap = 0;
    let mut guarded = Vec::new();
    let mut noops = 0;
    for (index, case) in cases.iter().enumerate() {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalInputRow"].clone()).unwrap();
        let foreign = import(
            &mut sql,
            &account,
            &row,
            &case["InputWorld"],
            100 + index as i64,
        );
        let before = image(&mut sql);
        let ctx = context(case);
        if !case["Selected"].as_bool().unwrap() || !case["CurrentOwner"].as_bool().unwrap() {
            // No-selected, unauthenticated, cross-owner and retired-session
            // guards run in the game layer before the selected-character API.
            assert_eq!(case["InputWorld"], case["AfterWorld"]);
            let final_row: CharacterRecord =
                serde_json::from_value(case["PhysicalFinalRow"].clone()).unwrap();
            same_row(&row, &final_row);
            assert!(plan_bootstrap(&row, &ctx).unwrap().is_none());
            assert_eq!(image(&mut sql), before);
            guarded.push(index);
            continue;
        }
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalFinalRow"].clone()).unwrap();
        let changed = row.state().unwrap() != expected.state().unwrap()
            || case["InputWorld"] != case["AfterWorld"];
        if !changed {
            no_update_triggers(&mut sql, true);
        }
        let (prepared, runtime) = store.prepare_social_blocks(&row, &ctx, (0, 0)).unwrap();
        if !changed {
            no_update_triggers(&mut sql, false);
            noops += 1;
        }
        packets(&prepared.packets, &case["Frames"]);
        same_row(&prepared.character, &expected);
        assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
        assert_eq!(
            prepared.snapshot.revision,
            100 + index as i64 + i64::from(changed)
        );
        if let Some(runtime) = runtime {
            assert_eq!(
                serde_json::to_value(runtime).unwrap(),
                case["Session"],
                "all runtime fields {}",
                case["Name"]
            );
            bootstrap += 1;
        } else {
            assert_eq!(
                case["BeforeSession"], case["Session"],
                "guarded bootstrap preserves runtime"
            );
        }
        let persisted = store.characters(&row.account_id).unwrap();
        assert_eq!(persisted.len(), 1);
        same_row(&persisted[0], &expected);
        same_row(&store.characters(&foreign.account_id).unwrap()[0], &foreign);
        assert_eq!(store.world_globals().unwrap(), case["AfterWorld"]);
        let after = image(&mut sql);
        assert_eq!(after.accounts, before.accounts);
        assert_eq!(after.documents, before.documents);
        if !changed {
            assert_eq!(
                after, before,
                "normal current-date bootstrap does not rewrite storage"
            );
        }
        selected_cases += 1;
    }
    assert_eq!(selected_cases, 22);
    assert_eq!(bootstrap, 19);
    assert_eq!(guarded, [19, 20, 21, 25]);
    assert!(noops >= 3);
    let case = &cases[0];
    let mut stale: CharacterRecord =
        serde_json::from_value(case["PhysicalInputRow"].clone()).unwrap();
    let mut state = stale.state().unwrap();
    state["fatigue_day"] = json!("20000101");
    state["fatigue"] = json!(3);
    stale.state_json = state.to_string();
    let ctx = context(case);
    let planned = plan_bootstrap(&stale, &ctx).unwrap().unwrap();
    assert_ne!(planned.character.state().unwrap(), stale.state().unwrap());
    let foreign = import(&mut sql, &account, &stale, &case["InputWorld"], 4000);
    let before = image(&mut sql);
    sql.query_drop("CREATE TRIGGER reject_bootstrap_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected bootstrap transaction rollback'").unwrap();
    assert!(matches!(
        store.prepare_social_blocks(&stale, &ctx, (0, 0)),
        Err(StoreError::Unavailable)
    ));
    sql.query_drop("DROP TRIGGER reject_bootstrap_world")
        .unwrap();
    assert_eq!(
        image(&mut sql),
        before,
        "fatigue reconciliation and complete profile remain unpublished on failure"
    );
    let (prepared, runtime) = store.prepare_social_blocks(&stale, &ctx, (0, 0)).unwrap();
    same_row(&prepared.character, &planned.character);
    assert_eq!(prepared.snapshot.revision, 4001);
    assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
    assert_eq!(
        serde_json::to_value(runtime.unwrap()).unwrap(),
        case["Session"]
    );
    packets(&prepared.packets, &case["Frames"]);
    same_row(
        &store.characters(&stale.account_id).unwrap()[0],
        &planned.character,
    );
    same_row(&store.characters(&foreign.account_id).unwrap()[0], &foreign);
    assert_eq!(image(&mut sql).documents, before.documents);
    let after = image(&mut sql);
    assert!(matches!(
        store.prepare_social_blocks(&stale, &ctx, (0, 0)),
        Err(StoreError::RevisionConflict)
    ));
    assert_eq!(
        image(&mut sql),
        after,
        "stale bootstrap request preserves committed state"
    );
    println!(
        "NATIVE_TUTORIAL_BOOTSTRAP_TRANSACTION_PASS cases=26 selected=22 bootstrap=19 guarded=4 noops={noops} rollback=actual retries=1 stale=reject foreign=preserved documents=preserved"
    );
}
