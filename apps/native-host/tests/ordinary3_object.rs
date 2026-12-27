use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_object::{Ordinary3ObjectContext, entry_json, plan39, resume},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::{Value, json};
use std::io::Read;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
#[test]
#[ignore = "actual C# Toby object C39, early hold/resume and SQL rejection; GitHub Actions only"]
fn actual_csharp_ordinary_three_toby_object_pending_resume_and_retry() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreeObject"];
    let meta = &data["Metadata"];
    assert_eq!(meta["Parent"], 3146);
    assert_eq!(
        meta["Point"],
        json!({"Quest":3157,"Count":1,"Collection":false})
    );
    assert_eq!(meta["TargetMatches"], true);
    assert_eq!(meta["Costs"], json!([]));
    assert_eq!(meta["MapStep"], false);
    assert_eq!(meta["SceneFlag"], 0);
    assert_eq!(meta["Reward"], json!({"Exp":0,"Gold":0,"Items":[]}));
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let guards = data["GuardCases"].as_array().unwrap();
    assert_eq!(guards.len(), 8);
    let mut commands = 0;
    let mut commits = 0;
    let mut candidates = 0;
    let mut rejected = 0;
    let mut held = 0;
    for family in cases.iter().chain(guards.iter()) {
        for case in family["Commands"].as_array().unwrap() {
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let before: RoomRuntime =
                serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
            let after: RoomRuntime = serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            assert_eq!(
                entry_json(before.dungeon_entered_at_ticks).unwrap(),
                case["EntryJson"],
                "all .NET ticks including 100ns precision {}",
                case["Name"]
            );
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: vec![row.clone()],
                globals: case["BeforeWorld"].clone(),
            };
            let context = Ordinary3ObjectContext {
                selected: case["Selected"].as_bool().unwrap(),
                current_owner: case["CurrentOwner"].as_bool().unwrap(),
                now: case["Now"].as_i64().unwrap(),
                siroco_chain_quest: case["SirocoChainQuest"].as_u64().unwrap() as u32,
                store_ok: case["StoreOk"].as_bool().unwrap(),
                runtime: &before,
            };
            let actual = if case["Kind"] == "Resume" {
                resume(&snapshot, &row, &context)
            } else {
                plan39(&snapshot, &row, &bytes(&case["Body"]), &context)
            }
            .unwrap();
            assert_eq!(
                actual.runtime, after,
                "all original Toby session fields {}/{}",
                family["Name"], case["Name"]
            );
            let expected: CharacterRecord = serde_json::from_value(if context.selected {
                case["SelectedAfter"].clone()
            } else {
                case["PhysicalAfterRow"].clone()
            })
            .unwrap();
            assert_eq!(
                actual.character.state().unwrap(),
                expected.state().unwrap(),
                "original exact quest state {}/{}",
                family["Name"],
                case["Name"]
            );
            let mut metadata = expected;
            metadata.state_json = actual.character.state_json.clone();
            assert_eq!(actual.character, metadata);
            assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
            let frames = case["Frames"].as_array().unwrap();
            assert_eq!(
                actual.packets.len(),
                frames.len(),
                "all original Toby packets"
            );
            for (packet, frame) in actual.packets.iter().zip(frames) {
                let frame = bytes(frame);
                let native = encode_native_server_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                    &packet.body,
                    packet.compressed,
                )
                .unwrap();
                if packet.class == 0 && packet.opcode == 342 {
                    assert_eq!(&native[..3], &frame[..3]);
                    assert_eq!(&native[7..16], &frame[7..16]);
                    let mut a = vec![];
                    let mut b = vec![];
                    flate2::read::ZlibDecoder::new(packet.body.as_slice())
                        .read_to_end(&mut a)
                        .unwrap();
                    flate2::read::ZlibDecoder::new(&frame[16..])
                        .read_to_end(&mut b)
                        .unwrap();
                    assert_eq!(a, b);
                } else {
                    assert_eq!(
                        native, frame,
                        "every original Toby packet byte {}",
                        packet.opcode
                    );
                }
            }
            if actual.candidate.is_some() {
                candidates += 1;
                if context.store_ok {
                    commits += 1;
                    assert_eq!(
                        actual.packets.iter().map(|p| p.opcode).collect::<Vec<_>>(),
                        vec![342, 21, 561]
                    );
                    let state = actual.character.state().unwrap();
                    assert!(
                        state["completed_quests"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(3157))
                    );
                    assert!(
                        !state["accepted_quests"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(3157))
                    );
                    assert!(
                        state["accepted_quests"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(3054))
                    );
                    for key in [
                        "npc_quest_ready",
                        "epic_hunt_counts",
                        "quest_hunt_ready",
                        "wisdom_map_ready",
                        "quest_clear_counts",
                        "quest_last_clear_day",
                    ] {
                        assert!(state[key].get("3157").is_none());
                        assert_eq!(state[key]["9999"], json!({"keep":true}));
                    }
                    assert_eq!(actual.runtime.destroyed_quest_objects[&76131][&13099], 1);
                } else {
                    rejected += 1;
                    assert!(actual.packets.is_empty());
                    assert_eq!(actual.character, row);
                    assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
                }
            }
            if before.pending_story_object.is_none()
                && actual.runtime.pending_story_object.is_some()
            {
                held += 1;
                let pending = actual.runtime.pending_story_object.as_ref().unwrap();
                assert_eq!(bytes(&pending["Body"]).len(), 70);
            }
            assert!(
                !actual
                    .packets
                    .iter()
                    .any(|p| matches!(p.opcode, 14 | 37 | 38 | 31)),
                "zero object reward/death/settlement packets"
            );
            commands += 1;
        }
    }
    assert_eq!(commands, 54);
    assert_eq!(candidates, 11);
    assert_eq!(commits, 9);
    assert_eq!(rejected, 2);
    assert_eq!(held, 7);
    assert_eq!(data["Sequences"].as_array().unwrap().len(), 1);
    let sequence = &data["Sequences"][0];
    assert_eq!(
        sequence["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["Opcode"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![39, 39, 37, 45, 37]
    );
    let final_row: CharacterRecord =
        serde_json::from_value(sequence["PhysicalFinalRow"].clone()).unwrap();
    assert!(
        final_row.state().unwrap()["completed_quests"]
            .as_array()
            .unwrap()
            .contains(&json!(3157))
    );
    // Selection synchronizes the Arad roster against the newly seeded account roster.
    // Audit that legitimate C4 change separately from the subsequent object sequence.
    let selected = &sequence["SelectionCheckpoint"];
    let entered = &sequence["EntryCheckpoint"];
    let owner = sequence["PhysicalInputRow"]["AccountId"].as_str().unwrap();
    let mut initial_world = sequence["BeforeWorld"].clone();
    let before_arad = &mut initial_world["AdventureAccounts"][owner]["AradState"];
    let selected_arad = &selected["World"]["AdventureAccounts"][owner]["AradState"];
    let mut arad: Value = serde_json::from_str(before_arad.as_str().unwrap()).unwrap();
    let after_arad: Value = serde_json::from_str(selected_arad.as_str().unwrap()).unwrap();
    assert_eq!(after_arad["Roster"]["Heroes"], json!([]));
    arad["Roster"]["Heroes"] = after_arad["Roster"]["Heroes"].clone();
    assert_eq!(arad, after_arad, "C4 only prunes the stale Arad heroes");
    *before_arad = selected_arad.clone();
    assert_eq!(
        initial_world, selected["World"],
        "all other C4 globals retained"
    );
    assert_eq!(selected["World"], entered["World"], "C16 preserves globals");
    let mut world = &entered["World"];
    let mut physical = &entered["PhysicalRow"];
    let mut runtime = &entered["Runtime"];
    for command in sequence["Commands"].as_array().unwrap() {
        assert_eq!(
            world, &command["BeforeWorld"],
            "continuous world checkpoint"
        );
        assert_eq!(
            physical, &command["PhysicalBeforeRow"],
            "continuous physical row"
        );
        assert_eq!(
            runtime, &command["BeforeRuntime"],
            "continuous session state"
        );
        assert_eq!(
            command["BeforeWorld"], command["AfterWorld"],
            "C39/C37/C45 preserve all globals"
        );
        world = &command["AfterWorld"];
        physical = &command["PhysicalAfterRow"];
        runtime = &command["AfterRuntime"];
    }
    assert_eq!(world, &sequence["AfterWorld"]);
    assert_eq!(physical, &sequence["PhysicalFinalRow"]);
    println!(
        "RUST_ORDINARY3_OBJECT_SOURCE_PASS cases={} commands={commands} commits={commits} candidates={candidates} rejected={rejected} held={held} sequence=early39,37,45,37 object=13099 step=3157",
        cases.len()
    );
}
