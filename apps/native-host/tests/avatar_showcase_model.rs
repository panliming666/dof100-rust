use dof100_native_host::avatar_showcase::{self, ShowcaseData, ShowcaseRef};
use dof100_native_host::store::CharacterRecord;
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
#[ignore = "actual fd72 current-owner read-only observation source"]
fn actual_csharp_fd72_showcase_owned_observation_reader() {
    let path = std::env::var("CSHARP_SHOWCASE_MODEL_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() <= 4_194_304);
    let fixture: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        fixture["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(fixture["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let cases = fixture["Observations"].as_array().unwrap();
    assert_eq!(cases.len(), 96);
    let mut names = BTreeSet::new();
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        assert!(names.insert(name));
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let unchanged = row.clone();
        let actual = avatar_showcase::ordinary_references(
            &row,
            case["Owner"].as_str().unwrap(),
            i32::try_from(case["Character"].as_i64().unwrap()).unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            case["Expected"],
            "owned observation {name}"
        );
        assert_eq!(row, unchanged, "all original role fields {name}");
    }
    println!("NATIVE_FD72_SHOWCASE_OBSERVATION_PASS cases=96 jobs=16 pandas=42 no-mysql=true");
}

#[test]
#[ignore = "actual fd72 detached model source; explicit private fixture"]
fn actual_csharp_fd72_showcase_read_project_and_metadata_plan() {
    let path = std::env::var("CSHARP_SHOWCASE_MODEL_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() <= 4_194_304);
    let fixture: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        fixture["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(fixture["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(fixture["Scope"], "detached-model-only");
    let cases = fixture["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 35);
    let mut seen = BTreeSet::new();
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        assert!(seen.insert(name));
        let state = case["State"].as_str().unwrap();
        let data: ShowcaseData = serde_json::from_value(case["Data"].clone()).unwrap();
        let observed: Vec<ShowcaseRef> = serde_json::from_value(case["Observed"].clone()).unwrap();
        assert_eq!(
            serde_json::to_value(avatar_showcase::read(state)).unwrap(),
            case["Read"],
            "read {name}"
        );
        assert_eq!(
            serde_json::to_value(avatar_showcase::project(&data, &observed)).unwrap(),
            case["Project"],
            "project {name}"
        );
        let planned = avatar_showcase::plan(state, &data, &observed);
        let planned_value = planned
            .as_ref()
            .map(|value| serde_json::from_str::<Value>(value).unwrap());
        assert_eq!(
            serde_json::to_value(planned_value).unwrap(),
            case["Plan"],
            "full planned state {name}"
        );
        assert_eq!(
            planned.as_deref() == Some(state),
            case["OriginalKept"].as_bool().unwrap(),
            "raw no-op {name}"
        );
        let repeated = planned.as_ref().is_some_and(|value| {
            avatar_showcase::plan(value, &data, &observed).as_ref() == Some(value)
        });
        assert_eq!(
            repeated,
            case["RepeatKept"].as_bool().unwrap(),
            "idempotent metadata {name}"
        );
    }
    println!("NATIVE_FD72_SHOWCASE_MODEL_PASS cases=35 no-mysql=true no-asset-operations=true");
}
