use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    daily_session::{DailyContext, DailySessionState, DailyStage, execute},
    room_loading::RoomRuntime,
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
#[path = "selection_packets.rs"]
mod packets;

fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["Game"]["DailySession"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    source
}
fn database() -> (NativeMysqlStore, Conn) {
    let name = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_rest_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("daily schema {error}"),
    };
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&name))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    (store, sql)
}
fn seed(sql: &mut Conn, case: &Value) -> DailySessionState {
    sql.query_drop("DROP TRIGGER IF EXISTS native_daily_session_fail")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let accounts: Vec<AccountRecord> = serde_json::from_value(case["AllAccounts"].clone()).unwrap();
    for (n, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:n,:row)",params!{"id"=>&account.id,"n"=>n as u32,"row"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let rows: Vec<CharacterRecord> = serde_json::from_value(case["AllCharacters"].clone()).unwrap();
    for (n, row) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:n,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"n"=>n as u32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    let snapshot = NativeAccountSnapshot {
        revision: case["InputRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
        globals: case["InputGlobals"].clone(),
    };
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    DailySessionState {
        snapshot,
        selected: serde_json::from_value(case["InputSelected"].clone()).unwrap(),
        runtime: serde_json::from_value(case["InputRuntime"].clone()).unwrap(),
    }
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "state {label}"
    );
    let mut row = expected.clone();
    row.state_json = actual.state_json.clone();
    assert_eq!(actual, &row, "all role metadata {label}");
}
fn selected_equal(actual: Option<&CharacterRecord>, expected: &Value, label: &str) {
    let expected: Option<CharacterRecord> = serde_json::from_value(expected.clone()).unwrap();
    match (actual, expected) {
        (Some(a), Some(e)) => equal(a, &e, label),
        (None, None) => {}
        _ => panic!("selected presence {label}"),
    }
}
fn final_state(store: &NativeMysqlStore, sql: &mut Conn, case: &Value, state: &DailySessionState) {
    assert_eq!(
        state.snapshot.revision,
        case["AfterRevision"].as_i64().unwrap()
    );
    assert_eq!(store.world_revision().unwrap(), state.snapshot.revision);
    assert_eq!(state.snapshot.globals, case["AfterGlobals"]);
    assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY character_id")
        .unwrap();
    let expected = case["AfterCharacters"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for row in rows {
        let row: CharacterRecord = serde_json::from_str(&row).unwrap();
        let expected: CharacterRecord = serde_json::from_value(
            expected
                .iter()
                .find(|r| r["Id"].as_u64() == Some(u64::from(row.id)))
                .unwrap()
                .clone(),
        )
        .unwrap();
        equal(&row, &expected, "all physical peers after pre-command");
    }
    selected_equal(
        state.selected.as_ref(),
        &case["FinalSelected"],
        "source logical Selected",
    );
    assert_eq!(
        state.runtime,
        serde_json::from_value::<RoomRuntime>(case["Runtime"].clone()).unwrap(),
        "complete source runtime, including untouched accepted cache"
    );
}

#[test]
#[ignore = "original network daily hook, real SQL outcomes and complete native send/runtime boundaries; GitHub Actions only"]
fn actual_csharp_daily_precommand_sql_frames_and_runtime_order() {
    let source = source();
    let family = &source["Game"]["DailySession"];
    let getters = family["Getters"].as_array().unwrap();
    assert_eq!(getters.len(), 8);
    for getter in getters {
        assert_eq!(
            dof100_native_host::daily_session::fatigue_body(
                &serde_json::from_value(getter["Row"].clone()).unwrap(),
                getter["Now"].as_i64().unwrap()
            )
            .as_slice(),
            STANDARD.decode(getter["Body"].as_str().unwrap()).unwrap()
        );
    }
    let guards = family["RentalGuards"].as_array().unwrap();
    assert_eq!(guards.len(), 4);
    for (index, guard) in guards.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(guard["Row"].clone()).unwrap();
        let now = guard["Now"].as_i64().unwrap();
        let old_state = row.state().unwrap();
        let normalized =
            dof100_native_host::daily_fatigue::normalize_fatigue(&old_state, now).unwrap();
        let changed = normalized != old_state;
        let mut updated = row.clone();
        if changed {
            updated.state_json = normalized.to_string();
        }
        assert_eq!(guard["Changed"], changed);
        assert_eq!(guard["RefreshRentals"], index < 3);
        if index > 0 {
            assert_eq!(guard["LiteralBefore"], false);
        }
        assert_eq!(
            changed
                && dof100_native_host::daily_session::rental_refresh_required(&updated, now)
                    .unwrap(),
            guard["RefreshRentals"].as_bool().unwrap(),
            "normalization canonicalizes escaped GrowthUntil before original rental suffix"
        );
    }
    let cases = family["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(family["HeaderCases"].as_array().unwrap())
        .chain(family["RentalCases"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 27);
    let (store, mut sql) = database();
    let mut writes = 0;
    let mut skipped = 0;
    let mut caught = 0;
    let mut frames = 0;
    for case in cases.iter().copied() {
        assert!(
            case["Error"].is_null(),
            "actual daily source {}",
            case["Name"]
        );
        let initial = seed(&mut sql, case);
        let accepted = initial.runtime.accepted_quests.clone();
        if case["FaultInjected"] == true || case["ZeroWriteTrap"] == true {
            sql.query_drop("CREATE TRIGGER native_daily_session_fail BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual pre-command daily world save rejected'").unwrap();
        }
        let context = DailyContext {
            account: case["Owner"].as_str().unwrap(),
            now: case["BeforeMillis"].as_i64().unwrap() / 1000,
            room_type: case["RoomType"].as_u64().unwrap() as u8,
            has_reward_grade: case["HasRewardGrade"].as_bool().unwrap(),
            epic: case["Epic"].as_bool().unwrap(),
        };
        let mut seen = 0;
        let mut saved = 0;
        let mut sequence = case["InputSequence"].as_u64().unwrap() as u16;
        let result = execute(&store, initial, &context, |publication| {
            saved += usize::from(publication.wrote);
            assert_eq!(
                publication.state.runtime.accepted_quests, accepted,
                "daily does not ApplyTicketRow or replace session accepted quests"
            );
            for packet in &publication.packets {
                let capture = &case["Captures"][seen];
                assert_eq!(capture["Index"].as_u64().unwrap() as usize, seen);
                assert_eq!(
                    publication.state.snapshot.revision,
                    capture["Revision"].as_i64().unwrap()
                );
                assert_eq!(publication.state.snapshot.globals, capture["Globals"]);
                selected_equal(
                    publication.state.selected.as_ref(),
                    &capture["Selected"],
                    "per-send source Selected",
                );
                assert_eq!(
                    publication.state.runtime,
                    serde_json::from_value::<RoomRuntime>(capture["Runtime"].clone()).unwrap(),
                    "each send observes exact pc buff assignment ordering"
                );
                let seq = if packet.compressed {
                    0
                } else {
                    let current = sequence;
                    sequence = sequence.wrapping_add(1);
                    current
                };
                let frame = dof100_wire::encode_native_server_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    seq,
                    &packet.body,
                    packet.compressed,
                )
                .unwrap();
                packets::compare(
                    frame,
                    &STANDARD
                        .decode(case["Frames"][seen].as_str().unwrap())
                        .unwrap(),
                    &format!("{} frame{seen}", case["Name"]),
                );
                seen += 1;
            }
            Ok(())
        });
        sql.query_drop("DROP TRIGGER IF EXISTS native_daily_session_fail")
            .unwrap();
        assert!(
            !result.close_transport && result.failure.is_none(),
            "daily component {:?}",
            result.failure
        );
        assert_eq!(seen, case["Frames"].as_array().unwrap().len());
        assert_eq!(saved, usize::from(result.wrote));
        assert_eq!(result.state.runtime.accepted_quests, accepted);
        let variant = case["Variant"].as_u64().unwrap();
        assert_eq!(result.attempted, !matches!(variant, 0..=2 | 19));
        assert_eq!(result.wrote, !matches!(variant, 0..=2 | 6 | 7 | 19));
        assert_eq!(result.caught.is_some(), matches!(variant, 6 | 7));
        final_state(&store, &mut sql, case, &result.state);
        if (16..=19).contains(&variant) {
            let physical: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
            let old: CharacterRecord =
                serde_json::from_value(case["InputSelected"].clone()).unwrap();
            assert_eq!(
                physical.state_json, old.state_json,
                "source raw CAS ignores only metadata changes"
            );
            assert_ne!(
                physical, old,
                "real current metadata differs from old selected header"
            );
            let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
            if variant == 19 {
                assert!(!result.attempted && !result.wrote && seen == 0);
                assert_ne!(final_row.name, old.name);
                assert_eq!(
                    result.state.selected.as_ref().unwrap().name,
                    old.name,
                    "same-day hook leaves old Selected intact despite newer physical metadata"
                );
            } else {
                assert_eq!(final_row.name, old.name);
                assert_eq!(final_row.level, old.level);
                assert_eq!(final_row.job, old.job);
            }
        }
        if variant >= 23 {
            let physical: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
            let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
            let before = physical.state().unwrap();
            let after = final_row.state().unwrap();
            for field in ["equipment", "inventory", "equipment_craft"] {
                assert_eq!(
                    before[field], after[field],
                    "rental refresh only publishes display: {field}"
                );
            }
            let equipment_frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| {
                    let bytes = STANDARD.decode(v.as_str().unwrap()).unwrap();
                    bytes[..3] == [0, 13, 0]
                })
                .count();
            assert_eq!(equipment_frames, if variant <= 26 { 2 } else { 0 });
        }
        writes += usize::from(result.wrote);
        skipped += usize::from(!result.attempted);
        caught += usize::from(result.caught.is_some());
        frames += seen;
        if variant == 14 {
            let next = STANDARD
                .decode(case["NextFrames"][0].as_str().unwrap())
                .unwrap();
            assert_eq!(&next[..3], &[1, 4, 0]);
            assert_eq!(
                next[16], 0,
                "C4 index rejection occurs after successful old-role daily publication"
            );
            assert_eq!(case["NextAckRevision"], case["AfterRevision"]);
        }
        if variant == 15 {
            assert_ne!(
                case["NextSelected"]["Id"], case["FinalSelected"]["Id"],
                "pre-command daily belongs to old selected role, not C4's requested target"
            );
            assert_eq!(case["NextSelected"]["Id"], case["Target"]["Id"]);
            assert!(
                case["NextAckRevision"].as_i64().unwrap()
                    >= case["AfterRevision"].as_i64().unwrap()
            );
        }
    }
    assert_eq!((writes, skipped, caught), (21, 4, 2));
    println!(
        "NATIVE_DAILY_SESSION_SQL_CSHARP_PASS cases={} frames={frames} writes={writes} same-day+no-selected+wrong-owner={skipped} stale+SQL-null={caught} PC=send-before-assignment C4=after-old-selected-refresh",
        cases.len()
    );
}

#[test]
#[ignore = "daily native output failure keeps prior SQL and stops pc assignment after rejected packet; GitHub Actions only"]
fn actual_csharp_daily_precommand_transport_failure_retains_saved_role() {
    let source = source();
    let cases = source["Game"]["DailySession"]["TransportCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 3);
    let (store, mut sql) = database();
    for (case, (stage, pc)) in cases.iter().zip([
        (DailyStage::Fatigue, 1250),
        (DailyStage::RemovePcBuff, 1250),
        (DailyStage::PcBuff, 0),
    ]) {
        assert_eq!(case["Error"], "IOException");
        assert_eq!(case["TransportFailed"], true);
        let initial = seed(&mut sql, case);
        let context = DailyContext {
            account: case["Owner"].as_str().unwrap(),
            now: case["BeforeMillis"].as_i64().unwrap() / 1000,
            room_type: 128,
            has_reward_grade: true,
            epic: true,
        };
        let mut reached = false;
        let mut sequence = case["InputSequence"].as_u64().unwrap() as u16;
        let mut sent = 0;
        let result = execute(&store, initial, &context, |publication| {
            for packet in &publication.packets {
                assert!(!reached);
                let seq = if packet.compressed {
                    0
                } else {
                    let current = sequence;
                    sequence = sequence.wrapping_add(1);
                    current
                };
                let frame = dof100_wire::encode_native_server_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    seq,
                    &packet.body,
                    packet.compressed,
                )
                .unwrap();
                if publication.stage == stage {
                    packets::compare(
                        frame,
                        &STANDARD
                            .decode(case["AttemptedFrame"].as_str().unwrap())
                            .unwrap(),
                        "actual rejected daily frame",
                    );
                } else {
                    packets::compare(
                        frame,
                        &STANDARD
                            .decode(case["Frames"][sent].as_str().unwrap())
                            .unwrap(),
                        "actual successful prefix before rejected daily frame",
                    );
                    sent += 1;
                }
            }
            if publication.stage == stage {
                reached = true;
                Err(StoreError::Unavailable)
            } else {
                assert!(!reached);
                Ok(())
            }
        });
        assert!(reached && result.wrote && result.close_transport);
        assert_eq!(result.failure, Some((stage, StoreError::Unavailable)));
        assert_eq!(result.state.runtime.pc_room_buff, pc);
        assert_eq!(sent, case["Frames"].as_array().unwrap().len());
        assert_eq!(
            result.state.runtime,
            serde_json::from_value::<RoomRuntime>(case["Runtime"].clone()).unwrap(),
            "a rejected send retains its exact source callback runtime before the following assignment"
        );
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        equal(
            result.state.selected.as_ref().unwrap(),
            &serde_json::from_value(case["FinalSelected"].clone()).unwrap(),
            "daily SQL survives output failure",
        );
        final_state(&store, &mut sql, case, &result.state);
    }
    println!(
        "NATIVE_DAILY_SESSION_TRANSPORT_CSHARP_PASS cases=3 writes=durable pc474+473=assignment-after-send later-publications=stopped"
    );
}

#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;

#[path = "support/daily_quest_reset.rs"]
mod daily_quest_reset;

#[path = "support/daily_rental_refresh.rs"]
mod daily_rental_refresh;
