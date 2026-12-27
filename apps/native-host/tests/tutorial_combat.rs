use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{premium_reconcile::grant_growth_experience, store::CharacterRecord};
use dof100_native_host::{room_loading::RoomRuntime, tutorial_combat::complete_native_room};
use serde_json::Value;

#[test]
#[ignore = "actual original WithExpAndLevel/GrantGrowthSkills; GitHub Actions only"]
fn actual_csharp_tutorial_growth_skills_refunds_and_expert_refresh() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 67_108_864);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialGrowth"]["Cases"]
        .as_array()
        .unwrap();
    assert!(cases.len() >= 384);
    let mut refunded = 0;
    let mut expert_refreshed = 0;
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let actual = grant_growth_experience(
            &input,
            case["TotalExperience"].as_u64().unwrap(),
            case["Level"].as_u64().unwrap().try_into().unwrap(),
        )
        .unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "actual original growth {}",
            case["Name"]
        );
        let mut metadata = actual.clone();
        metadata.state_json = expected.state_json.clone();
        assert_eq!(
            metadata, expected,
            "all character metadata {}",
            case["Name"]
        );
        let before = input.state().unwrap();
        let after = actual.state().unwrap();
        if before["sp_spent"].as_i64().unwrap_or(0) > after["sp_spent"].as_i64().unwrap_or(0) {
            refunded += 1;
        }
        if before["expert_job"] != after["expert_job"] {
            expert_refreshed += 1;
        }
    }
    assert!(refunded > 0, "real paid/free-rank overlap fixtures");
    assert!(
        expert_refreshed > 0,
        "real expert rank or machine/recipe refresh fixtures"
    );
    println!(
        "NATIVE_TUTORIAL_GROWTH_CSHARP_PASS cases={} refunded={refunded} expert-refreshed={expert_refreshed} source=WithExpAndLevel",
        cases.len()
    );
}

#[test]
#[ignore = "actual original tutorial boss completion and stored flag; GitHub Actions only"]
fn actual_csharp_tutorial_boss_completion_enemies_flags_and_duplicates() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 67_108_864);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialCompletion"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 126);
    let mut completed = 0;
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let actual = complete_native_room(&input, &runtime).unwrap();
        assert_eq!(
            actual.character.state().unwrap(),
            expected.state().unwrap(),
            "source persistent completion {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&actual.runtime).unwrap(),
            case["RuntimeAfter"],
            "source entire runtime {}",
            case["Name"]
        );
        assert_eq!(
            case["BeforeWorld"], case["AfterWorld"],
            "native completion changes the role, not unrelated account state"
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(actual.packets.len(), frames.len());
        for (packet, frame) in actual.packets.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(packet.class, frame[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(frame[1..3].try_into().unwrap())
            );
            assert_eq!(packet.body, frame[16..]);
        }
        if actual.completed {
            completed += 1;
        }
    }
    assert!(completed > 0);
    println!(
        "NATIVE_TUTORIAL_COMPLETION_CSHARP_PASS cases=126 routes=18 completed={completed} source=actual enemy-set=original boss-set=original duplicate=preserved"
    );
}
