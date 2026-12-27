use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime,
    store::CharacterRecord,
    tutorial_finish::{plan46, plan117},
};
use serde_json::Value;

#[test]
#[ignore = "original tutorial C117 N115 and completion hook without C39 rewards; GitHub Actions only"]
fn actual_csharp_tutorial_boss_check_actor_boundaries_and_completion() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialBossCheck"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 183);
    let mut completed = 0;
    let mut failures = 0;
    let mut empty_boss_loads = 0;
    for case in cases {
        let before: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let after: RoomRuntime = serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let owns = case["CurrentOwner"].as_bool().unwrap();
        let plan = plan117(&before, &runtime, owns, &body).unwrap();
        let expected_frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let packets = plan
            .packets
            .iter()
            .map(|p| (p.class, p.opcode, p.body.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            plan.character.state().unwrap(),
            expected.state().unwrap(),
            "{}",
            case["Name"]
        );
        assert_eq!(plan.runtime, after, "{}", case["Name"]);
        assert_eq!(packets, expected_frames, "{}", case["Name"]);
        assert_eq!(
            case["BeforeWorldHash"], case["AfterWorldHash"],
            "{}",
            case["Name"]
        );
        for field in [
            "exp",
            "skills",
            "sp_spent",
            "inventory",
            "equipment",
            "durability",
            "dungeon_reward_receipts",
        ] {
            assert_eq!(
                before.state().unwrap()[field],
                expected.state().unwrap()[field],
                "{} C117 awards no C39 effects: {field}",
                case["Name"]
            );
        }
        assert_eq!(
            runtime.killed_by_map, after.killed_by_map,
            "{}",
            case["Name"]
        );
        assert_eq!(runtime.kills, after.kills, "{}", case["Name"]);
        assert_eq!(runtime.ground_drops, after.ground_drops, "{}", case["Name"]);
        if owns {
            let actor = body
                .get(2..4)
                .map_or(0, |bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
            assert_eq!(
                packets[0],
                (0, 115, vec![1, 1, actor as u8, (actor >> 8) as u8])
            );
            if runtime.dungeon_id == 7115 {
                assert_eq!(runtime, after);
            }
            if case["BossRoomWasEmpty"] == true && matches!(case["Variant"].as_u64(), Some(2 | 4)) {
                empty_boss_loads += 1;
                assert!(runtime.op31_sent && runtime.settlement_started);
                assert_eq!(before.state().unwrap()["tutorial_finished"], true);
                assert_eq!(
                    runtime, after,
                    "empty boss room was already completed by actual C37"
                );
                assert_eq!(packets.len(), 1);
            }
            if packets.len() == 2 {
                completed += 1;
                assert_eq!(packets[1], (0, 31, vec![0]));
                assert_eq!(expected.state().unwrap()["tutorial_finished"], true);
                assert!(after.op31_sent && after.settlement_started);
            } else {
                assert_eq!(packets.len(), 1);
            }
        } else {
            failures += 1;
            assert_eq!(packets, vec![(1, 117, vec![0, 20, 0])]);
        }
    }
    assert_eq!((completed, failures, empty_boss_loads), (32, 3, 4));
    println!(
        "NATIVE_TUTORIAL_BOSS_CHECK_CSHARP_PASS cases=183 routes=18 actor=offset2 N115=183-guards completed=32 empty-boss-already-completed-by-C37=4 no-exp=actual no-wear=actual no-drops=actual repeat=actual"
    );
}

#[test]
#[ignore = "original tutorial C46 marker and dispatcher guards; GitHub Actions only"]
fn actual_csharp_tutorial_finish_marker_phase_body_and_repeats() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialFinish"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 183);
    let mut marked = 0;
    let mut failures = 0;
    let mut unchanged = 0;
    for case in cases {
        let before: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let after: RoomRuntime = serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let owns = case["CurrentOwner"].as_bool().unwrap();
        let plan = plan46(&before, &runtime, owns).unwrap();
        assert_eq!(
            plan.character.state().unwrap(),
            expected.state().unwrap(),
            "{}",
            case["Name"]
        );
        assert_eq!(plan.character.level, expected.level, "{}", case["Name"]);
        assert_eq!(plan.runtime, after, "{}", case["Name"]);
        assert_eq!(
            case["BeforeWorldHash"], case["AfterWorldHash"],
            "{} unrelated ledgers",
            case["Name"]
        );
        assert_eq!(
            runtime, after,
            "{} C46 leaves run flags unchanged",
            case["Name"]
        );
        let expected_frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let packets = plan
            .packets
            .iter()
            .map(|p| (p.class, p.opcode, p.body.clone()))
            .collect::<Vec<_>>();
        assert_eq!(packets, expected_frames, "{}", case["Name"]);
        if !owns {
            failures += 1;
            assert_eq!(packets, vec![(1, 46, vec![0, 20, 0])]);
        } else {
            assert!(
                packets.is_empty(),
                "{} tutorials have no settlement ACK/card packets",
                case["Name"]
            );
            if runtime.dungeon_id != 7115 && !runtime.op31_sent {
                assert_eq!(before.state().unwrap(), expected.state().unwrap());
            } else {
                assert_eq!(expected.state().unwrap()["tutorial_finished"], true);
            }
        }
        if before.state().unwrap() != expected.state().unwrap() {
            marked += 1;
        } else {
            unchanged += 1;
            assert_eq!(
                plan.character.state_json, before.state_json,
                "{} preserve no-write input",
                case["Name"]
            );
        }
    }
    assert!(marked >= 18 && unchanged > 100);
    assert_eq!(failures, 3);
    println!(
        "NATIVE_TUTORIAL_FINISH_CSHARP_PASS cases=183 routes=18 marker=durable phase-body=original guards=3 no-ack=actual no-cards=actual repeat=zero-write"
    );
}
