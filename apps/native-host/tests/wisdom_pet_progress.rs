use dof100_native_host::{store::CharacterRecord, wisdom_pillar::pet_progress};
use serde_json::Value;
#[test]
#[ignore = "actual fd72 PetProgress.Grow over all source definitions and paid-fatigue boundaries"]
fn actual_fd72_complete_pet_progress() {
    let path = std::env::var("CSHARP_WISDOM_PET_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        source["Metadata"],
        serde_json::from_slice::<Value>(include_bytes!(
            "../resources/native-entry/wisdom-pet-growth.json"
        ))
        .unwrap()
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 6834);
    for (i, case) in cases.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let got = pet_progress::grow_state(
            &row,
            &row.state().unwrap(),
            case["Serial"].as_u64().unwrap() as u32,
            case["Fatigue"].as_i64().unwrap() as i32,
        );
        assert_eq!(
            got.is_err(),
            !case["Error"].is_null(),
            "source error index={i}"
        );
        if let Ok(result) = got {
            let actual = result.unwrap_or_else(|| row.state_json.clone());
            assert_eq!(
                actual,
                case["After"].as_str().unwrap(),
                "source full raw pet state index={i}"
            );
        }
    }
    println!("NATIVE_FD72_PET_PROGRESS_PASS forms=1999 cases=6834 raw-state=true");
}
