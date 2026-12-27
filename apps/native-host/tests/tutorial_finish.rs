use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime, store::CharacterRecord, tutorial_finish::plan46,
};
use serde_json::Value;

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
