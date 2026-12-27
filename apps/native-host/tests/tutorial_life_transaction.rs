use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name =
        std::env::var("RUST_LIFE_TEST_DATABASE").expect("isolated tutorial-life schema in Actions");
    assert!(
        name.strip_prefix("dnf100_life_rust_")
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
    foreign_account.id = "tutorial_life_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "life-foreign".to_owned();
    assert_ne!(row.id, foreign.id);
    // The source Guild seed leaves exactly this one owner row. A peer on the
    // same owner would change account progress; only a foreign owner is added.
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
            json!({"proof":"life commands never open mailbox"}),
        ),
        ("life-unrelated-document", json!({"foreign":[3,2,1]})),
    ] {
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,7,:payload)",
            params! {"key"=>key,"payload"=>payload.to_string()},
        )
        .unwrap();
    }
    foreign
}
fn packets(actual: &[EntryPacket], source: &Value) {
    let source = source.as_array().unwrap();
    assert_eq!(actual.len(), source.len());
    for (actual, expected) in actual.iter().zip(source) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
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
        assert_eq!(
            encoded, expected,
            "entire life frame opcode{}",
            actual.opcode
        );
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
fn no_updates(sql: &mut Conn, enable: bool) {
    if enable {
        sql.query_drop("CREATE TRIGGER life_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER life_noop_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life no-op must not update role'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER life_noop_world").unwrap();
        sql.query_drop("DROP TRIGGER life_noop_character").unwrap();
    }
}

#[test]
#[ignore = "real C# C40/C41 cases, isolated MySQL atomic failures and no-op triggers; GitHub Actions only"]
fn actual_csharp_tutorial_life_atomic_payment_noop_failure_retry_and_scope() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let mut sql = sql();
    sql.query_drop("CREATE TRIGGER life_never_update_account BEFORE UPDATE ON cn100_accounts FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life must not update account'").unwrap();
    sql.query_drop("CREATE TRIGGER life_never_update_document BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life must not update documents'").unwrap();
    let mut death = 0;
    let mut revival = 0;
    let mut guards = 0;
    let mut noops = 0;
    let mut paid = 0;
    let mut replays = 0;
    let mut world_failure = false;
    let mut character_failure = false;
    for (family, opcode, total) in [
        ("TutorialDeath", 40u16, 72usize),
        ("TutorialRevival", 41u16, 108usize),
    ] {
        let data = &source["Game"][family];
        let cases = data["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), total);
        for (index, case) in cases.iter().enumerate() {
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
            let globals = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
            assert!(globals.is_object());
            assert_eq!(case["BeforeWorldHash"], case["AfterWorldHash"]);
            let revision = if opcode == 40 { 1000 } else { 2000 } + index as i64;
            let foreign = import(&mut sql, &account, &row, globals, revision);
            let before = image(&mut sql);
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let now = case
                .get("Now")
                .and_then(Value::as_i64)
                .unwrap_or(1_798_300_000);
            let mut stale = row.clone();
            stale.name.push_str(" stale");
            assert!(matches!(
                store.prepare_tutorial_life(&stale, &runtime, opcode, &body, now),
                Err(StoreError::RevisionConflict)
            ));
            assert_eq!(image(&mut sql), before, "stale role {}", case["Name"]);
            let mut wrong_owner = row.clone();
            wrong_owner.account_id = foreign.account_id.clone();
            assert!(matches!(
                store.prepare_tutorial_life(&wrong_owner, &runtime, opcode, &body, now),
                Err(StoreError::InvalidRecord)
            ));
            assert_eq!(image(&mut sql), before, "wrong owner {}", case["Name"]);
            if case["CurrentOwner"] != true {
                // Socket retirement/authentication is a game guard. This Store
                // API owns only the persisted role/account scope checked above.
                guards += 1;
                continue;
            }
            let changed = row.state().unwrap() != expected.state().unwrap();
            if changed && !world_failure {
                let initial_runtime = runtime.clone();
                sql.query_drop("CREATE TRIGGER life_reject_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life actual world rollback'").unwrap();
                assert!(matches!(
                    store.prepare_tutorial_life(&row, &runtime, opcode, &body, now),
                    Err(StoreError::Unavailable)
                ));
                assert_eq!(
                    image(&mut sql),
                    before,
                    "coin role rolled back after world failure"
                );
                assert_eq!(runtime, initial_runtime);
                sql.query_drop("DROP TRIGGER life_reject_world").unwrap();
                world_failure = true;
            }
            if changed && !character_failure {
                sql.query_drop("CREATE TRIGGER life_reject_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='life actual role rollback'").unwrap();
                assert!(matches!(
                    store.prepare_tutorial_life(&row, &runtime, opcode, &body, now),
                    Err(StoreError::Unavailable)
                ));
                assert_eq!(
                    image(&mut sql),
                    before,
                    "world and role stay unchanged after role failure"
                );
                sql.query_drop("DROP TRIGGER life_reject_character")
                    .unwrap();
                character_failure = true;
            }
            if !changed {
                no_updates(&mut sql, true);
            }
            let (prepared, after) = store
                .prepare_tutorial_life(&row, &runtime, opcode, &body, now)
                .unwrap();
            if !changed {
                no_updates(&mut sql, false);
                noops += 1;
                assert_eq!(
                    image(&mut sql),
                    before,
                    "runtime-only/rejected command must not update SQL {}",
                    case["Name"]
                );
            }
            same_row(&prepared.character, &expected);
            assert_eq!(after, expected_runtime, "{}", case["Name"]);
            packets(&prepared.packets, &case["Frames"]);
            assert_eq!(prepared.snapshot.revision, revision + i64::from(changed));
            assert_eq!(prepared.snapshot.globals, *globals);
            assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
            let after_image = image(&mut sql);
            assert_eq!(after_image.accounts, before.accounts);
            assert_eq!(after_image.documents, before.documents);
            assert_eq!(after_image.world.1, before.world.1);
            if opcode == 40 {
                death += 1;
            } else {
                revival += 1;
            }
            if opcode == 41
                && prepared
                    .packets
                    .first()
                    .is_some_and(|packet| packet.body.first() == Some(&1))
            {
                paid += 1;
                assert!(runtime.player_dead && !after.player_dead);
                assert_eq!(
                    after.paid_revival_entry_ticks,
                    runtime.dungeon_entered_at_ticks
                );
                assert_eq!(after.potion_ready_at, runtime.potion_ready_at);
                no_updates(&mut sql, true);
                let (repeat, retained) = store
                    .prepare_tutorial_life(&prepared.character, &after, 41, &body, now)
                    .unwrap();
                no_updates(&mut sql, false);
                assert_eq!(
                    image(&mut sql),
                    after_image,
                    "no second coin payment before a new real death"
                );
                same_row(&repeat.character, &prepared.character);
                assert_eq!(retained, after);
                assert_eq!(repeat.snapshot.revision, prepared.snapshot.revision);
                assert_eq!(repeat.packets.len(), 1);
                assert_eq!(
                    (
                        repeat.packets[0].class,
                        repeat.packets[0].opcode,
                        repeat.packets[0].body.clone()
                    ),
                    (1, 41, vec![0, 0, 0])
                );
                replays += 1;
                if changed {
                    assert!(matches!(
                        store.prepare_tutorial_life(&row, &runtime, 41, &body, now),
                        Err(StoreError::RevisionConflict)
                    ));
                    assert_eq!(image(&mut sql), after_image);
                }
            }
        }
    }
    sql.query_drop("DROP TRIGGER life_never_update_account")
        .unwrap();
    sql.query_drop("DROP TRIGGER life_never_update_document")
        .unwrap();
    assert_eq!(
        (death, revival, guards, paid, replays),
        (60, 96, 24, 34, 34)
    );
    assert!(world_failure && character_failure && noops > 100);
    println!(
        "NATIVE_TUTORIAL_LIFE_TRANSACTION_PASS source-cases=180 scoped=156 death=60 revival=96 source-guards=24 succeeded=34 second-payment=zero world-failure=rollback role-failure=rollback retry=actual noops={noops} paid-run=preserved cooldown=source foreign=preserved documents=preserved"
    );
}
