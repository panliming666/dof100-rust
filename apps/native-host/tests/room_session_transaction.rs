use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{AdventureCommandContext, AdventureProgress, AdventureSession},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::Read;

fn database() -> String {
    let name = std::env::var("RUST_ROOM_SESSION_TEST_DATABASE")
        .expect("isolated tutorial-room_session schema in Actions");
    assert!(
        name.strip_prefix("dnf100_room_session_rust_")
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
            assert!(actual.compressed);
            assert_eq!(&encoded[..3], &expected[..3]);
            assert_eq!(&encoded[7..16], &expected[7..16]);
            let mut native = Vec::new();
            let mut source = Vec::new();
            flate2::read::ZlibDecoder::new(actual.body.as_slice())
                .read_to_end(&mut native)
                .unwrap();
            flate2::read::ZlibDecoder::new(&expected[16..])
                .read_to_end(&mut source)
                .unwrap();
            assert_eq!(native, source, "all logical completed quest bytes");
        } else {
            assert_eq!(
                encoded, expected,
                "actual room session frame opcode{}",
                actual.opcode
            );
        }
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
    foreign_account.id = "room_session_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "room_session-foreign".to_owned();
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
            json!({"proof":"room_session does not change mailbox"}),
        ),
        ("room_session-unrelated-document", json!({"proof":[3,2,1]})),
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
        sql.query_drop("CREATE TRIGGER room_session_noop_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='room_session no-op must not update world'").unwrap();
        sql.query_drop("CREATE TRIGGER room_session_noop_character BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='room_session no-op must not update character'").unwrap();
    } else {
        sql.query_drop("DROP TRIGGER room_session_noop_world")
            .unwrap();
        sql.query_drop("DROP TRIGGER room_session_noop_character")
            .unwrap();
    }
}

#[test]
#[ignore = "actual C# room plans with isolated MySQL failure triggers; GitHub Actions only"]
fn actual_csharp_room_session_commit_noop_rollback_and_retained_run() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    let mut sql = sql();
    let mut loading = 0;
    for (index, case) in source["Game"]["RoomLoading"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        if case["Selected"] != true
            || case["CurrentOwner"] != true
            || case["HasRoom"] != true
            || case["RoomType"] != 128
            || case["PrivilegeEnabled"] != false
        {
            continue;
        }
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        import(
            &mut sql,
            &account,
            &row,
            &case["InputWorld"],
            100 + index as i64,
        );
        let before = image(&mut sql);
        let runtime: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        no_update_triggers(&mut sql, true);
        let (prepared, after) = store
            .prepare_room_loading(&row, &runtime, case["Now"].as_i64().unwrap())
            .unwrap();
        no_update_triggers(&mut sql, false);
        same_row(&prepared.character, &expected);
        packets(&prepared.packets, &case["Frames"]);
        assert_eq!(
            serde_json::to_value(after).unwrap(),
            case["Runtime"],
            "entire committed loading state {}",
            case["Name"]
        );
        assert_eq!(
            image(&mut sql),
            before,
            "loading retains foreign owner and unrelated documents"
        );
        loading += 1;
    }
    assert!(loading >= 18);
    let mut receipts = 0;
    let mut noops = 0;
    let mut rollback = false;
    for (index, case) in source["Game"]["TutorialCompletion"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let foreign = import(
            &mut sql,
            &account,
            &row,
            &case["BeforeWorld"],
            1000 + index as i64,
        );
        let before = image(&mut sql);
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let changed = row != expected;
        if changed && !rollback {
            sql.query_drop("CREATE TRIGGER room_receipt_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='room receipt rollback'").unwrap();
            assert!(matches!(
                store.prepare_room_loading(&row, &runtime, 1_798_300_000),
                Err(StoreError::Unavailable)
            ));
            assert_eq!(
                image(&mut sql),
                before,
                "failed world write rolls role completion back"
            );
            sql.query_drop("DROP TRIGGER room_receipt_rollback")
                .unwrap();
            rollback = true;
        }
        if !changed {
            no_update_triggers(&mut sql, true);
        }
        let (prepared, after) = store
            .prepare_room_loading(&row, &runtime, 1_798_300_000)
            .unwrap();
        if !changed {
            no_update_triggers(&mut sql, false);
            noops += 1;
        }
        same_row(&prepared.character, &expected);
        assert_eq!(
            prepared.snapshot.revision,
            1000 + index as i64 + i64::from(changed)
        );
        assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
        assert_eq!(
            after.op31_sent,
            case["RuntimeAfter"]["Op31Sent"].as_bool().unwrap()
        );
        assert_eq!(
            after.settlement_started,
            case["RuntimeAfter"]["SettlementStarted"].as_bool().unwrap()
        );
        assert_eq!(
            after.dungeon_entered_at_ticks,
            runtime.dungeon_entered_at_ticks
        );
        assert_eq!(after.ground_drops, runtime.ground_drops);
        assert_eq!(after.killed_by_map, runtime.killed_by_map);
        let completion: Vec<_> = prepared
            .packets
            .into_iter()
            .filter(|p| p.opcode == 31)
            .collect();
        packets(&completion, &case["Frames"]);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        let before_stale = image(&mut sql);
        let mut stale = prepared.character.clone();
        stale.name.push_str("stale");
        assert!(matches!(
            store.prepare_room_loading(&stale, &after, 1_798_300_000),
            Err(StoreError::RevisionConflict)
        ));
        assert_eq!(image(&mut sql), before_stale);
        if changed {
            receipts += 1;
        }
    }
    assert!(rollback && receipts > 0 && noops > 0);
    let mut exits = 0;
    let mut exit_rollback = false;
    for route in source["Game"]["TownExit"]["Cases"].as_array().unwrap() {
        for case in route["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| case["Opcode"] == 42)
        {
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let view = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
            let mut runtime = RoomRuntime {
                map_id: 43210,
                room: 7,
                dungeon_entered_at_ticks: 621355968000123456,
                kills: 17,
                op43_count: 9,
                ..Default::default()
            };
            runtime
                .killed_by_map
                .insert(43210, [12, 34].into_iter().collect());
            runtime.apply_exit(view);
            import(&mut sql, &account, &row, &case["BeforeWorld"], 5000 + exits);
            let before = image(&mut sql);
            let changed = case["StorageChanged"].as_bool().unwrap();
            let body = decode(&case["Body"]);
            let now = case["Now"].as_i64().unwrap();
            if changed && !exit_rollback {
                sql.query_drop("CREATE TRIGGER exit_receipt_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='exit receipt rollback'").unwrap();
                assert!(matches!(
                    store.prepare_town_exit_command(&row, &runtime, 42, &body, now, (0, 0)),
                    Err(StoreError::Unavailable)
                ));
                assert_eq!(image(&mut sql), before);
                sql.query_drop("DROP TRIGGER exit_receipt_rollback")
                    .unwrap();
                exit_rollback = true;
            }
            if !changed {
                no_update_triggers(&mut sql, true);
            }
            let (prepared, after) = store
                .prepare_town_exit_command(&row, &runtime, 42, &body, now, (0, 0))
                .unwrap();
            if !changed {
                no_update_triggers(&mut sql, false);
                assert_eq!(image(&mut sql), before);
            }
            same_row(&prepared.character, &expected);
            assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
            packets(&prepared.packets, &case["Frames"]);
            assert_eq!(
                serde_json::to_value(after.exit_view()).unwrap(),
                case["AfterRuntime"]
            );
            assert_eq!(after.map_id, runtime.map_id);
            assert_eq!(
                after.dungeon_entered_at_ticks,
                runtime.dungeon_entered_at_ticks
            );
            assert_eq!(after.killed_by_map, runtime.killed_by_map);
            assert_eq!(
                (after.kills, after.op43_count),
                (runtime.kills, runtime.op43_count)
            );
            exits += 1;
        }
    }
    assert_eq!(exits, 36);
    assert!(exit_rollback);
    let mut pickups = 0;
    let mut pickup_rollback = false;
    for case in source["Game"]["TutorialGold"]["Cases"].as_array().unwrap() {
        if case["CurrentOwner"] != true {
            continue;
        }
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["PostRow"].clone()).unwrap();
        let foreign = import(
            &mut sql,
            &account,
            &row,
            &case["BeforeWorld"],
            8000 + pickups,
        );
        for (ordinal, value) in case["SourceOwnerRoster"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let other: CharacterRecord = serde_json::from_value(value.clone()).unwrap();
            if other.id == row.id {
                continue;
            }
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:record)", params!{"id"=>other.id,"account"=>&other.account_id,"slot"=>other.slot,"name"=>&other.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(&other).unwrap()}).unwrap();
        }
        let before = image(&mut sql);
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let snapshot = store.account_snapshot(&row.account_id).unwrap();
        let mut cache = AdventureSession::from_snapshot(&snapshot, row.id, now).unwrap();
        cache.owner = case["AdventureBefore"]["AdventureOwner"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        cache.day = case["AdventureBefore"]["AdventureDay"]
            .as_i64()
            .unwrap()
            .try_into()
            .unwrap();
        cache.progress =
            serde_json::from_value(case["AdventureBefore"]["Adventure"].clone()).unwrap();
        let context = AdventureCommandContext {
            before: &row,
            runtime: &runtime,
            cache: &cache,
            now,
            guild: (0, 0),
        };
        let body = decode(&case["Body"]);
        let changed = row.state().unwrap() != expected.state().unwrap()
            || case["BeforeWorld"] != case["PostWorld"];
        if changed && !pickup_rollback {
            sql.query_drop("CREATE TRIGGER gold_receipt_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='gold receipt rollback'").unwrap();
            assert!(matches!(
                store.prepare_tutorial_command(&context, 43, &body),
                Err(StoreError::Unavailable)
            ));
            assert_eq!(
                image(&mut sql),
                before,
                "gold, receipt and income challenge roll back together"
            );
            sql.query_drop("DROP TRIGGER gold_receipt_rollback")
                .unwrap();
            pickup_rollback = true;
        }
        if !changed {
            no_update_triggers(&mut sql, true);
        }
        let result = store.prepare_tutorial_command(&context, 43, &body).unwrap();
        let (prepared, after, adventure) = (result.prepared, result.runtime, result.adventure);
        if !changed {
            no_update_triggers(&mut sql, false);
            assert_eq!(image(&mut sql), before);
        }
        same_row(&prepared.character, &expected);
        assert_eq!(prepared.snapshot.globals, case["PostWorld"]);
        assert_eq!(serde_json::to_value(after).unwrap(), case["RuntimeAfter"]);
        let progress: AdventureProgress =
            serde_json::from_value(case["AdventureAfter"]["Adventure"].clone()).unwrap();
        assert_eq!(adventure.progress, progress);
        let mut frames = case["Frames"].as_array().unwrap().clone();
        frames.extend(case["PostFrames"].as_array().unwrap().clone());
        packets(&prepared.packets, &Value::Array(frames));
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        pickups += 1;
    }
    assert!(pickups >= 18 && pickup_rollback);
    let mut finish_commands = 0;
    let mut finish_rollback = false;
    for (name, opcode) in [("TutorialFinish", 46), ("TutorialBossCheck", 117)] {
        for case in source["Game"][name]["Cases"].as_array().unwrap() {
            if case["CurrentOwner"] != true {
                continue;
            }
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let globals =
                json!({"proof":"tutorial finish does not alter owner ledgers","unrelated":[3,2,1]});
            let foreign = import(&mut sql, &account, &row, &globals, 10000 + finish_commands);
            let before = image(&mut sql);
            let body = decode(&case["Body"]);
            let changed = row.state().unwrap() != expected.state().unwrap();
            if changed && !finish_rollback {
                sql.query_drop("CREATE TRIGGER finish_receipt_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='finish receipt rollback'").unwrap();
                assert!(matches!(
                    store.prepare_tutorial_finish(&row, &runtime, opcode, &body),
                    Err(StoreError::Unavailable)
                ));
                assert_eq!(image(&mut sql), before);
                sql.query_drop("DROP TRIGGER finish_receipt_rollback")
                    .unwrap();
                finish_rollback = true;
            }
            if !changed {
                no_update_triggers(&mut sql, true);
            }
            let (prepared, after) = store
                .prepare_tutorial_finish(&row, &runtime, opcode, &body)
                .unwrap();
            if !changed {
                no_update_triggers(&mut sql, false);
                assert_eq!(image(&mut sql), before);
            }
            same_row(&prepared.character, &expected);
            packets(&prepared.packets, &case["Frames"]);
            assert_eq!(serde_json::to_value(after).unwrap(), case["RuntimeAfter"]);
            assert_eq!(prepared.snapshot.globals, globals);
            assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
            finish_commands += 1;
        }
    }
    assert!(finish_commands >= 350 && finish_rollback);
    let mut ordinary_entries = 0;
    let mut entry_rollback = false;
    for case in source["Game"]["TownMovement"]["EntryCases"]
        .as_array()
        .unwrap()
    {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RoomBefore"].clone()).unwrap();
        let foreign = import(
            &mut sql,
            &account,
            &row,
            &case["BeforeWorld"],
            12000 + ordinary_entries,
        );
        let before = image(&mut sql);
        let body = decode(&case["Body"]);
        let now = case["Now"].as_i64().unwrap();
        let ticks = case["EnteredTicks"].as_i64().unwrap();
        if !entry_rollback {
            sql.query_drop("CREATE TRIGGER ordinary_entry_rollback BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary entry rollback'").unwrap();
            assert!(matches!(
                store.prepare_ordinary3_entry(&row, &runtime, &body, now, ticks, (0, 0)),
                Err(StoreError::Unavailable)
            ));
            assert_eq!(
                image(&mut sql),
                before,
                "entry fatigue and pruned switch roll back together"
            );
            sql.query_drop("DROP TRIGGER ordinary_entry_rollback")
                .unwrap();
            let mut stale = row.clone();
            let mut state = stale.state().unwrap();
            state["gold"] = json!(123);
            stale.state_json = state.to_string();
            assert!(matches!(
                store.prepare_ordinary3_entry(&stale, &runtime, &body, now, ticks, (0, 0)),
                Err(StoreError::RevisionConflict)
            ));
            assert_eq!(
                image(&mut sql),
                before,
                "stale ordinary entry does not debit fatigue"
            );
            entry_rollback = true;
        }
        let (prepared, after) = store
            .prepare_ordinary3_entry(&row, &runtime, &body, now, ticks, (0, 0))
            .unwrap();
        same_row(&prepared.character, &expected);
        assert_eq!(
            serde_json::to_value(after).unwrap(),
            case["RoomAfter"],
            "source ordinary entry run ledger"
        );
        packets(&prepared.packets, &case["CommandFrames"]);
        assert_eq!(prepared.snapshot.globals, case["AfterWorld"]);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        ordinary_entries += 1;
    }
    assert_eq!(ordinary_entries, 18);
    assert!(entry_rollback);
    let ordinary = &source["Game"]["OrdinaryThreeRoom"];
    let mut ordinary_moves = 0;
    let commands = ordinary["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|route| route["Commands"].as_array().unwrap())
        .chain(ordinary["ProbeCases"].as_array().unwrap());
    for case in commands.filter(|case| {
        case["Opcode"] == 45 && case["Selected"] == true && case["CurrentOwner"] == true
    }) {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let foreign = import(
            &mut sql,
            &account,
            &row,
            &case["BeforeWorld"],
            14000 + ordinary_moves,
        );
        let before = image(&mut sql);
        no_update_triggers(&mut sql, true);
        let (prepared, after) = store
            .prepare_room_transition(
                &row,
                &runtime,
                &decode(&case["Body"]),
                case["Now"].as_i64().unwrap(),
            )
            .unwrap();
        no_update_triggers(&mut sql, false);
        assert_eq!(
            image(&mut sql),
            before,
            "ordinary room movement never writes account or character"
        );
        same_row(&prepared.character, &row);
        assert_eq!(serde_json::to_value(after).unwrap(), case["AfterRuntime"]);
        packets(&prepared.packets, &case["Frames"]);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        ordinary_moves += 1;
    }
    assert!(ordinary_moves >= 87);
    println!(
        "NATIVE_ROOM_SESSION_TRANSACTION_PASS loading={loading} completion=126 exits={exits} pickups={pickups} finish-boss={finish_commands} ordinary-entry={ordinary_entries} ordinary-moves={ordinary_moves} receipts={receipts} noops={noops} rollback=actual,exit,gold,finish,entry run=retained stale=rejected owner=isolated"
    );
}
