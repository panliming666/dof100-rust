use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime, store::CharacterRecord, tutorial_life::plan40,
};
use serde_json::Value;

#[test]
#[ignore = "actual ordinary tutorial C40 life publication; GitHub Actions only"]
fn actual_csharp_tutorial_death_payload_cooldowns_duplicates_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialDeath"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 72);
    let mut notified = 0;
    let mut failed = 0;
    let mut silent = 0;
    for case in cases {
        let before: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let after: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let owns = case["CurrentOwner"].as_bool().unwrap();
        let plan = plan40(&before, &runtime, owns, &body).unwrap();
        assert_eq!(
            plan.character.state_json, before.state_json,
            "{}",
            case["Name"]
        );
        assert_eq!(
            before.state_json, after.state_json,
            "{} source persistent role",
            case["Name"]
        );
        assert_eq!(
            case["BeforeWorldHash"], case["AfterWorldHash"],
            "{} source ledger",
            case["Name"]
        );
        assert_eq!(plan.runtime, expected_runtime, "{}", case["Name"]);
        let frames = case["Frames"]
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
        assert_eq!(packets, frames, "{}", case["Name"]);
        if !owns {
            failed += 1;
            assert_eq!(packets, vec![(1, 40, vec![0, 20, 0])]);
        } else if runtime.phase == "Dungeon" && !runtime.settlement_started && body.len() == 6 {
            notified += 1;
            assert!(plan.runtime.player_dead && plan.runtime.potion_ready_at.is_empty());
            let mut expected = before.id.to_le_bytes().to_vec();
            expected.extend([0, 0]);
            assert_eq!(packets, vec![(0, 32, expected)]);
        } else {
            silent += 1;
            assert!(packets.is_empty());
            assert_eq!(runtime, plan.runtime);
        }
    }
    assert_eq!((notified, failed, silent), (40, 12, 20));
    println!(
        "NATIVE_TUTORIAL_DEATH_CSHARP_PASS cases=72 routes=18 life32=40 guards=12 silent=20 cooldown=all-cleared duplicate=actual no-sql-write=actual"
    );
}
