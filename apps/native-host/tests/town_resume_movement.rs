use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_entry::validate_ordinary_entry_character_with_switch,
    town_movement::{
        self, RememberBoundary, ResumeAuthority, TownMovementContext, TownMovementRuntime, resume,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
#[path = "support/town_resume_source.rs"]
mod town_resume_source;
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn runtime(value: &Value) -> TownMovementRuntime {
    serde_json::from_value(value.clone()).unwrap()
}
fn same_row(actual: &CharacterRecord, expected: &Value) {
    let mut expected = row(expected);
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(*actual, expected);
}
fn database() -> String {
    let name = std::env::var("RUST_RESUME_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_resume_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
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
fn physical(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn snapshot(case: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: case["BeforeRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        globals: case["BeforeWorld"].clone(),
        characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
    }
}
fn seed(sql: &mut Conn, case: &Value) {
    sql.query_drop("DROP TRIGGER IF EXISTS resume_movement_fault")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>serde_json::to_string(&account).unwrap()},
    )
    .unwrap();
    for (ordinal, role) in case["Characters"].as_array().unwrap().iter().enumerate() {
        let role = row(role);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(&role).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:world WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"world"=>case["BeforeWorld"].to_string()}).unwrap();
}
fn source() -> Value {
    town_resume_source::component("TownResumeMovement")
}
fn policy(case: &Value) -> resume::Policy {
    resume::Policy {
        channel_type: case["ChannelType"].as_u64().unwrap() as u8,
        special_run_kind: case["SpecialRunKind"].as_i64().unwrap() as i32,
        blade_restricted: case["BladeRestricted"].as_bool().unwrap(),
    }
}
#[test]
#[ignore = "actual Source C4/movement/held packets and SQL publication checkpoints; GitHub Actions only"]
fn actual_csharp_town_resume_movement_admission_and_publication_boundaries() {
    let source = source();
    let catalog = resume::TownResumeCatalog::from_source_json(
        &serde_json::to_vec(&source["Metadata"]).unwrap(),
    )
    .unwrap();
    let admissions = source["AdmissionCases"].as_array().unwrap();
    assert_eq!(admissions.len(), 7);
    for case in admissions {
        validate_ordinary_entry_character_with_switch(&row(&case["RowBefore"])).unwrap();
        validate_ordinary_entry_character_with_switch(&row(&case["SelectedAfter"])).unwrap();
        assert!(!case["Frames"].as_array().unwrap().is_empty());
        assert_eq!(
            serde_json::to_value(resume::read(&row(&case["SelectedAfter"]))).unwrap(),
            case["LastRead"]
        );
    }
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("resume movement fixture {error:?}"),
    };
    let mut db = sql();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    let (mut before_scene, mut after_scene, mut frames, mut transport_failures) = (0, 0, 0, 0);
    for case in cases {
        seed(&mut db, case);
        let selected = row(&case["SelectedBefore"]);
        let before = runtime(&case["BeforeRuntime"]);
        let snapshot = snapshot(case);
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let context = TownMovementContext {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            tick: case["Tick"].as_i64().unwrap(),
            runtime: &before,
        };
        let authority = ResumeAuthority {
            catalog: &catalog,
            policy: policy(case),
        };
        let plan = if case["Held"] == true {
            town_movement::poll_held_with_resume(Some(&selected), &context, authority)
        } else {
            town_movement::plan_with_resume(
                Some(&snapshot),
                Some(&selected),
                case["Opcode"].as_u64().unwrap() as u16,
                &body,
                &context,
                authority,
            )
        }
        .unwrap();
        let state = resume::State {
            snapshot,
            selected: Some(selected.clone()),
            runtime: resume::Runtime {
                phase: before.location.phase.clone(),
                position: resume::Position {
                    town: before.location.town,
                    area: before.location.area,
                    x: before.location.x,
                    y: before.location.y,
                    dir: before.location.dir,
                },
                in_login_room: before.in_login_room,
                seria_entry_town: before.seria_entry_town,
            },
        };
        if case["SqlFault"] == true {
            db.query_drop("CREATE TRIGGER resume_movement_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='resume movement source rollback proof'").unwrap();
        }
        let boundary = plan.remember.as_ref().map(|transition| transition.boundary);
        if boundary == Some(RememberBoundary::BeforeScene) {
            before_scene += 1;
        }
        let expected_frames = case["Frames"].as_array().unwrap();
        let published = case["Published"].as_array().unwrap();
        let transport_failure = !case["FailedPublishOpcode"].is_null();
        if transport_failure {
            transport_failures += 1;
            assert_eq!(case["TransportException"], "System.IO.IOException");
            assert_eq!(case["FailedWrites"], 1);
            assert_eq!(plan.movement.packets.len(), 2);
            assert!(expected_frames.len() < plan.movement.packets.len());
            assert_eq!(
                plan.movement.packets[expected_frames.len()].opcode,
                case["FailedPublishOpcode"].as_u64().unwrap() as u16
            );
        } else {
            assert_eq!(
                plan.movement.packets.len(),
                expected_frames.len(),
                "{}",
                case["Name"]
            );
        }
        assert_eq!(published.len(), expected_frames.len());
        let mut observed = 0;
        let execution = town_movement::execute_with_resume(
            &store,
            authority,
            state,
            plan,
            context.current_owner,
            context.now,
            |packet, scene, state| {
                if case["FailedPublishOpcode"].as_u64() == Some(u64::from(packet.opcode)) {
                    return Err(StoreError::Unavailable);
                }
                let expected = &expected_frames[observed];
                let checkpoint = &published[observed];
                let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
                let wire = encode_native_server_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    u16::from_le_bytes(expected[11..13].try_into().unwrap()),
                    &packet.body,
                    packet.compressed,
                )
                .unwrap();
                assert_eq!(wire, expected, "{}", case["Name"]);
                assert_eq!(
                    runtime(&checkpoint["State"]["Runtime"]),
                    *scene,
                    "source volatile publication checkpoint {}",
                    case["Name"]
                );
                same_row(
                    state.selected.as_ref().unwrap(),
                    &checkpoint["State"]["Selected"],
                );
                same_row(
                    &physical(&mut db, selected.id),
                    &checkpoint["State"]["PhysicalRow"],
                );
                assert_eq!(
                    store.world_revision().unwrap(),
                    checkpoint["State"]["Revision"].as_i64().unwrap()
                );
                assert_eq!(store.world_globals().unwrap(), checkpoint["State"]["World"]);
                frames += 1;
                observed += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(observed, expected_frames.len());
        assert_eq!(execution.packets_written, expected_frames.len());
        assert_eq!(execution.publish_error.is_some(), transport_failure);
        if boundary == Some(RememberBoundary::AfterScene) && !transport_failure {
            after_scene += 1;
        }
        if case["SqlFault"] == true || case["Stale"] == true {
            assert_eq!(
                execution.remember_outcome,
                Some(resume::RememberOutcome::WriteConflict)
            );
        }
        db.query_drop("DROP TRIGGER IF EXISTS resume_movement_fault")
            .unwrap();
        assert_eq!(
            execution.runtime,
            runtime(&case["AfterRuntime"]),
            "{}",
            case["Name"]
        );
        same_row(
            execution.state.selected.as_ref().unwrap(),
            &case["SelectedAfter"],
        );
        same_row(&physical(&mut db, selected.id), &case["PhysicalAfterRow"]);
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterWorld"]);
        // Unknown pairs remain outside production admission even if the saved
        // object is malformed. No new arbitrary town/area travel is admitted.
        let mut unknown = before.clone();
        unknown.location.town = u32::MAX;
        unknown.location.area = 99;
        let context = TownMovementContext {
            runtime: &unknown,
            ..context
        };
        assert!(
            town_movement::plan_with_resume(
                None,
                Some(&selected),
                35,
                &[0; 7],
                &context,
                authority
            )
            .is_err()
        );
    }
    assert_eq!((before_scene, after_scene), (8, 3));
    assert_eq!((frames, transport_failures), (21, 3));
    // Source's full public table is the authority; the old 38-only paths retain
    // their previous opt-in boundary until the host explicitly chooses resume.
    assert!(catalog.contains_public_region(39, 0));
    assert!(!catalog.contains_public_region(38, 0));
    assert!(!catalog.contains_public_region(35, 0));
    assert!(!catalog.contains_public_region(u32::MAX, 0));
    assert_eq!(source["Metadata"]["Regions"].as_array().unwrap().len(), 92);
    println!(
        "RUST_TOWN_RESUME_MOVEMENT_SOURCE_PASS cases=17 admission=7 frames={frames} transport-failures={transport_failures} before-scene={before_scene} after-scene={after_scene} physical-selected=separate source=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
}
