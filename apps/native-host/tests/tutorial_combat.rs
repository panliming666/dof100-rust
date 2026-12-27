use dof100_native_host::{premium_reconcile::grant_growth_experience, store::CharacterRecord};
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
