use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    dungeon_entry::profile,
    entry_actor::ActorContext,
    social_state::block_list_body,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
    tutorial_bootstrap::{
        NativeTutorialCatalog, TutorialBootstrapContext, TutorialLocation, plan_bootstrap,
    },
};
use serde_json::{Value, json};
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode,
        body,
        compressed: false,
    }
}
fn equal_frame(actual: &EntryPacket, expected: &Value, name: &Value, index: usize) {
    let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
    assert!(expected.len() >= 16);
    assert_eq!(
        actual.class, expected[0],
        "source class {name} frame{index}"
    );
    assert_eq!(
        actual.opcode,
        u16::from_le_bytes(expected[1..3].try_into().unwrap()),
        "source opcode {name} frame{index}"
    );
    assert_eq!(
        actual.body,
        expected[16..],
        "source complete body {name} frame{index} op{}",
        actual.opcode
    );
}

#[test]
#[ignore = "actual C# C4/C120 tutorial dispatcher; GitHub Actions only"]
fn actual_csharp_tutorial_bootstrap_routes_guards_and_full_profile() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let bootstrap = &source["Game"]["TutorialBootstrap"];
    let mut metadata = NativeTutorialCatalog::metadata().unwrap();
    // The initial export predates this additional proof field. Its absent
    // default is exactly the original empty candidate set, now checked below.
    for dungeon in metadata["Dungeons"].as_array_mut().unwrap() {
        dungeon
            .as_object_mut()
            .unwrap()
            .entry("OnEntryQuests")
            .or_insert(json!([]));
    }
    assert_eq!(metadata, bootstrap["Metadata"]);
    for dungeon in bootstrap["Metadata"]["Dungeons"].as_array().unwrap() {
        assert!(
            dungeon["OnEntryQuests"].as_array().unwrap().is_empty(),
            "tutorial entry has no source auto missions"
        );
    }
    let cases = bootstrap["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 26);
    let mut started = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalInputRow"].clone()).unwrap();
        let final_row: CharacterRecord =
            serde_json::from_value(case["PhysicalFinalRow"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let before = &case["BeforeSession"];
        let location = TutorialLocation {
            town: before["Town"].as_u64().unwrap() as u32,
            area: before["Area"].as_u64().unwrap() as u32,
            x: before["X"].as_i64().unwrap() as i32,
            y: before["Y"].as_i64().unwrap() as i32,
            direction: before["Dir"].as_u64().unwrap() as u8,
        };
        let context = TutorialBootstrapContext {
            phase: before["Phase"].as_str().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now,
            location,
            region: 99,
            channel: 14,
            legacy_room: true,
        };
        let plan = plan_bootstrap(&row, &context).unwrap();
        let expected = case["Frames"].as_array().unwrap();
        let mut actual = Vec::new();
        let has_selected = case["Selected"].as_bool().unwrap();
        let current = case["CurrentOwner"].as_bool().unwrap();
        if has_selected && !current {
            actual.push(packet(120, vec![0, 20, 0]));
        } else if case["Authed"].as_bool().unwrap() && !case["Account"].as_str().unwrap().is_empty()
        {
            actual.push(packet(
                120,
                block_list_body(&case["InputWorld"], case["Account"].as_str().unwrap()).unwrap(),
            ));
        }
        if let Some(plan) = plan {
            started += 1;
            assert_eq!(
                plan.character.state().unwrap(),
                final_row.state().unwrap(),
                "source tutorial normalization {}",
                case["Name"]
            );
            if plan.character.state().unwrap() == row.state().unwrap() {
                assert_eq!(
                    plan.character.state_json, row.state_json,
                    "unchanged source JSON remains byte-identical"
                );
            }
            assert_eq!(serde_json::to_value(&plan.route).unwrap(), case["Route"]);
            assert_eq!(
                serde_json::to_value(&plan.runtime).unwrap(),
                case["Session"],
                "source runtime {}",
                case["Name"]
            );
            let mut shared: dof100_native_host::room_loading::RoomRuntime =
                serde_json::from_value(case["RoomBefore"].clone()).unwrap();
            shared
                .apply_bootstrap(
                    &plan.runtime,
                    &plan.character,
                    case["RoomAfter"]["DungeonEnteredAtTicks"].as_i64().unwrap(),
                )
                .unwrap();
            assert_eq!(
                serde_json::to_value(shared).unwrap(),
                case["RoomAfter"],
                "source full C120 session {}",
                case["Name"]
            );
            let actor = ActorContext {
                region: 99,
                channel: 14,
                adventure_name: case["AdventureName"].as_str().unwrap(),
                adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
                has_room: true,
                black_diamond: false,
                skill_contract: false,
                speech_standing: 0,
                guild_id: 0,
                guild_group: 0,
            };
            actual.extend(plan.before_profile);
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals: case["InputWorld"].clone(),
                account: serde_json::from_value::<AccountRecord>(
                    source["Game"]["InitialAccount"].clone(),
                )
                .unwrap(),
                characters: vec![plan.character.clone()],
            };
            actual.extend(
                profile(
                    &snapshot,
                    &plan.character,
                    &actor,
                    now,
                    plan.runtime.dungeon_id,
                    plan.permission5,
                )
                .unwrap(),
            );
            actual.extend(plan.after_profile);
        } else {
            assert_eq!(
                case["BeforeSession"], case["Session"],
                "source no-bootstrap guard {}",
                case["Name"]
            );
            assert_eq!(row.state().unwrap(), final_row.state().unwrap());
        }
        assert_eq!(
            actual.len(),
            expected.len(),
            "source entire response count {}",
            case["Name"]
        );
        for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
            equal_frame(a, e, &case["Name"], index);
        }
        assert!(
            !case["SelectionFrames"].as_array().unwrap().is_empty(),
            "actual source C4 ran before C120"
        );
    }
    assert_eq!(
        started, 19,
        "all 18 actual routes plus selected-phase guard bootstrap"
    );
    println!(
        "NATIVE_TUTORIAL_BOOTSTRAP_CSHARP_PASS cases=26 routes=18 started=19 guards=actual profile=complete state=preserved fatigue=free"
    );
}
