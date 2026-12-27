use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::Read;

fn database() -> String {
    let name = std::env::var("RUST_COMPLETION_TEST_DATABASE")
        .expect("isolated completion-projection schema in Actions");
    assert!(
        name.strip_prefix("dnf100_completion_rust_")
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
fn packets(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        let sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
        let encoded = encode_native_server_packet(
            MessageKey {
                class: actual.class,
                opcode: actual.opcode,
            },
            sequence,
            &actual.body,
            actual.compressed,
        )
        .unwrap();
        if actual.class == 0 && actual.opcode == 342 {
            // The two implementations may choose different valid DEFLATE
            // streams. Preserve every header flag and the full decoded body.
            assert_eq!(&encoded[..3], &expected[..3]);
            assert_eq!(&encoded[7..16], &expected[7..16]);
            let mut rust = Vec::new();
            let mut csharp = Vec::new();
            flate2::read::ZlibDecoder::new(&encoded[16..])
                .read_to_end(&mut rust)
                .unwrap();
            flate2::read::ZlibDecoder::new(&expected[16..])
                .read_to_end(&mut csharp)
                .unwrap();
            assert_eq!(rust, csharp, "actual completion-projection full N342 body");
            continue;
        }
        assert_eq!(
            encoded, expected,
            "actual completion-projection frame opcode{}",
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
    owner_roster: &[CharacterRecord],
    globals: &Value,
    revision: i64,
) -> CharacterRecord {
    sql.query_drop("DELETE FROM cn100_documents").unwrap();
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "completion_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = (60001..u16::MAX)
        .find(|id| owner_roster.iter().all(|r| r.id != *id))
        .unwrap();
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "completion-foreign".to_owned();
    assert!(owner_roster.iter().all(|r| r.account_id == row.account_id));
    assert_eq!(owner_roster.iter().filter(|r| r.id == row.id).count(), 1);
    // Preserve the actual source owner roster: an invented owner peer changes
    // adventure level and therefore the dynamically generated actor packets.
    for (ordinal, character) in owner_roster
        .iter()
        .chain(std::iter::once(&foreign))
        .enumerate()
    {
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
            json!({"proof":"completion does not change mailbox"}),
        ),
        ("completion-unrelated-document", json!({"proof":[3,2,1]})),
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
        sql.query_drop("CREATE TRIGGER completion_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='completion no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER completion_noop_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='completion no-op must not update character'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER completion_noop_world")
            .unwrap();
        sql.query_drop("DROP TRIGGER completion_noop_character")
            .unwrap();
    }
}

fn owner_roster(case: &Value) -> Vec<CharacterRecord> {
    serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap()
}
fn guild(case: &Value) -> (u32, u32) {
    (
        case["SceneGuild"].as_u64().unwrap().try_into().unwrap(),
        case["SceneCircle"].as_u64().unwrap().try_into().unwrap(),
    )
}
fn row(case: &Value, key: &str) -> CharacterRecord {
    serde_json::from_value(case[key].clone()).unwrap()
}
fn assert_persisted(
    store: &NativeMysqlStore,
    expected: &CharacterRecord,
    roster: &[CharacterRecord],
    foreign: &CharacterRecord,
) {
    let actual = store.characters(&expected.account_id).unwrap();
    assert_eq!(actual.len(), roster.len());
    for before in roster {
        let actual = actual.iter().find(|r| r.id == before.id).unwrap();
        same_row(
            actual,
            if before.id == expected.id {
                expected
            } else {
                before
            },
        );
    }
    same_row(&store.characters(&foreign.account_id).unwrap()[0], foreign);
}

#[test]
#[ignore = "actual C# completion-ticket socket projection with isolated MySQL rollback triggers; GitHub Actions only"]
fn actual_csharp_completion_projection_commit_rollback_and_zero_write() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["CompletionProjection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 17);
    let evidence = &cases[16]["FixedMaterialEvidence"];
    assert_eq!(evidence["Quest"], 3346);
    assert_eq!(evidence["Requirements"], json!([3033, 30, 3166, 10]));
    assert_eq!(evidence["Held"], 30);
    assert_eq!(evidence["PhysicalHeld"], 0);
    assert_eq!(evidence["Remaining"], 2);
    assert_eq!(evidence["PhysicalRemaining"], 3);
    assert_eq!(evidence["PublishedRemaining"], 2);
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let mut sql = sql();
    let mut enabled = 0;
    let mut disabled = 0;
    let mut noops = 0;
    let mut writes = 0;
    for (index, case) in cases.iter().enumerate() {
        let before_row = row(case, "PhysicalBeforeRow");
        let expected = row(case, "PhysicalAfterRow");
        assert!(
            case["RepeatFrames"].as_array().unwrap().is_empty(),
            "same-session projection is marked once {}",
            case["Name"]
        );
        assert!(case["RepeatedMarked"].as_bool().unwrap());
        let changed = case["StorageChanged"].as_bool().unwrap();
        if !case["ProjectionRequired"].as_bool().unwrap() {
            // The socket layer marks a stage-zero/no-event role without opening
            // this selected-character transaction. Preserve that source split.
            assert!(case["Frames"].as_array().unwrap().is_empty());
            assert!(case["Marked"].as_bool().unwrap());
            assert!(!changed);
            assert_eq!(before_row, expected);
            assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
            disabled += 1;
            continue;
        }
        assert!(!case["Frames"].as_array().unwrap().is_empty());
        let roster = owner_roster(case);
        assert_eq!(
            roster.iter().find(|r| r.id == before_row.id).unwrap(),
            &before_row
        );
        let revision = 1000 + index as i64;
        let foreign = import(
            &mut sql,
            &account,
            &before_row,
            &roster,
            &case["BeforeWorld"],
            revision,
        );
        let before = image(&mut sql);
        if !changed {
            no_update_triggers(&mut sql, true);
        }
        let prepared = store
            .prepare_completion_projection(&before_row, case["Now"].as_i64().unwrap(), guild(case))
            .unwrap();
        if !changed {
            no_update_triggers(&mut sql, false);
            noops += 1;
        } else {
            writes += 1;
        }
        packets(&prepared.packets, &case["Frames"]);
        same_row(&prepared.character, &expected);
        assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
        assert_eq!(prepared.snapshot.revision, revision + i64::from(changed));
        assert_persisted(&store, &expected, &roster, &foreign);
        assert_eq!(store.world_globals().unwrap(), case["AfterWorld"]);
        let after = image(&mut sql);
        assert_eq!(after.accounts, before.accounts);
        assert_eq!(after.documents, before.documents);
        if !changed {
            assert_eq!(
                after, before,
                "stable completion hook performs zero SQL updates {}",
                case["Name"]
            );
        }
        enabled += 1;
    }
    assert_eq!(enabled, 15);
    assert_eq!(disabled, 2);
    assert!(noops > 0 && writes > 0);
    let case = cases
        .iter()
        .find(|c| {
            c["ProjectionRequired"] == true
                && c["StorageChanged"] == true
                && row(c, "PhysicalBeforeRow").state().unwrap()
                    != row(c, "PhysicalAfterRow").state().unwrap()
        })
        .expect("source case changes actual completion/skills/slots for atomic rollback");
    let before_row = row(case, "PhysicalBeforeRow");
    let expected = row(case, "PhysicalAfterRow");
    let roster = owner_roster(case);
    let foreign = import(
        &mut sql,
        &account,
        &before_row,
        &roster,
        &case["BeforeWorld"],
        9000,
    );
    let before = image(&mut sql);
    sql.query_drop("CREATE TRIGGER reject_completion_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='expected completion projection rollback'").unwrap();
    assert!(matches!(
        store.prepare_completion_projection(
            &before_row,
            case["Now"].as_i64().unwrap(),
            guild(case)
        ),
        Err(StoreError::Unavailable)
    ));
    sql.query_drop("DROP TRIGGER reject_completion_world")
        .unwrap();
    assert_eq!(
        image(&mut sql),
        before,
        "failed world update rolls back the preceding character write and returns no prepared packets"
    );
    let prepared = store
        .prepare_completion_projection(&before_row, case["Now"].as_i64().unwrap(), guild(case))
        .unwrap();
    packets(&prepared.packets, &case["Frames"]);
    same_row(&prepared.character, &expected);
    assert_eq!(prepared.snapshot.revision, 9001);
    assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
    assert_persisted(&store, &expected, &roster, &foreign);
    let committed = image(&mut sql);
    assert_eq!(committed.accounts, before.accounts);
    assert_eq!(committed.documents, before.documents);
    assert!(matches!(
        store.prepare_completion_projection(
            &before_row,
            case["Now"].as_i64().unwrap(),
            guild(case)
        ),
        Err(StoreError::RevisionConflict)
    ));
    assert_eq!(
        image(&mut sql),
        committed,
        "stale source row leaves the successfully committed projection intact"
    );
    println!(
        "NATIVE_COMPLETION_PROJECTION_TRANSACTION_PASS enabled={enabled} disabled={disabled} writes={writes} zero-write={noops} rollback=actual retry=success stale=reject roster=source foreign=preserved documents=preserved frames=complete"
    );
}
