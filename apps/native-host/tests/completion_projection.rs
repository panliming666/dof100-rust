use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    completion_projection::plan,
    entry_actor::ActorContext,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::io::Read;

fn packets(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "complete socket prefix {name}"
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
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
        if actual.class == 0 && actual.opcode == 342 {
            assert_eq!(expected[0], 0);
            assert_eq!(u16::from_le_bytes(expected[1..3].try_into().unwrap()), 342);
            // Compression implementations may choose different valid DEFLATE
            // streams. Compare every byte of the original completed bitmap.
            assert!(actual.compressed);
            assert_eq!(
                &encoded[7..16],
                &expected[7..16],
                "compressed wire header {name}"
            );
            let mut native = Vec::new();
            let mut source = Vec::new();
            flate2::read::ZlibDecoder::new(actual.body.as_slice())
                .read_to_end(&mut native)
                .unwrap();
            flate2::read::ZlibDecoder::new(&expected[16..])
                .read_to_end(&mut source)
                .unwrap();
            assert_eq!(native, source, "completed bitmap {name} frame {index}");
        } else {
            assert_eq!(
                encoded, expected,
                "complete source wire {name} frame {index}"
            );
        }
    }
}
#[test]
#[ignore = "actual C# socket completion hook; GitHub Actions only"]
fn actual_csharp_completion_projection_socket_hook() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["CompletionProjection"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    let mut projected = 0;
    let mut stable = 0;
    let mut changed = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        if case["Variant"].as_u64() == Some(16) {
            let source_runtime: CharacterRecord =
                serde_json::from_value(case["Row"].clone()).unwrap();
            assert!(
                source_runtime.state().unwrap()["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item[0].as_i64() == Some(363)
                        && item[1].as_i64() == Some(3033)
                        && item[2].as_i64().is_some_and(|count| count > 0)),
                "source runtime carries the shared account material"
            );
            for physical in [&row, &expected] {
                assert!(
                    physical.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|item| item[1].as_i64() != Some(3033)),
                    "shared material remains outside physical role SQL"
                );
            }
            assert!(
                case["BeforeWorld"]["AccountFixedMaterials"][row.account_id.as_str()]["Counts"][0]
                    .as_i64()
                    .is_some_and(|count| count > 0)
            );
        }
        let snapshot = NativeAccountSnapshot {
            revision: case["PhysicalBeforeRevision"].as_i64().unwrap(),
            account: account.clone(),
            globals: case["BeforeWorld"].clone(),
            characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
        };
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: case["AdventureName"].as_str().unwrap(),
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: case["SkillContract"].as_bool().unwrap(),
            speech_standing: case["Standing"].as_i64().unwrap() as i32,
            guild_id: case["SceneGuild"].as_u64().unwrap() as u32,
            guild_group: case["SceneCircle"].as_u64().unwrap() as u32,
        };
        let plan = plan(&snapshot, &row, case["Now"].as_i64().unwrap(), &context).unwrap();
        assert_eq!(
            plan.required,
            case["ProjectionRequired"].as_bool().unwrap(),
            "source predicate {}",
            case["Name"]
        );
        assert_eq!(plan.marked, case["Marked"].as_bool().unwrap());
        assert_eq!(
            plan.character.state().unwrap(),
            expected.state().unwrap(),
            "source stored state {}",
            case["Name"]
        );
        let mut expected_metadata = expected.clone();
        expected_metadata.state_json = plan.character.state_json.clone();
        assert_eq!(
            plan.character, expected_metadata,
            "all other role fields {}",
            case["Name"]
        );
        assert_eq!(
            case["BeforeWorld"], case["AfterWorld"],
            "projection preserves world {}",
            case["Name"]
        );
        packets(&plan.packets, &case["Frames"], &case["Name"]);
        assert!(case["RepeatedMarked"].as_bool().unwrap());
        assert!(case["RepeatFrames"].as_array().unwrap().is_empty());
        if plan.required {
            projected += 1;
            if case["StorageChanged"].as_bool().unwrap() {
                changed += 1;
            } else {
                stable += 1;
            }
        } else {
            assert!(plan.packets.is_empty());
            assert_eq!(row, plan.character);
            assert_eq!(case["StorageChanged"], false);
        }
    }
    assert_eq!(projected, 15);
    assert!(stable >= 1);
    assert!(changed >= 1);
    println!(
        "RUST_COMPLETION_PROJECTION_SOURCE_PASS cases={} projected={projected} stable={stable} changed={changed} socket-prefix=all-fields repeat=source-mark",
        cases.len()
    );
}
