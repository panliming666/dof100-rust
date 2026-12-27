use dof100_native_host::{
    selection_allowance::apply_room_and_diamond,
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
#[test]
#[ignore = "actual C# ApplyRoomAndDiamond and physical SQL commits; GitHub Actions only"]
fn actual_csharp_selection_room_and_diamond_allowance_ledgers() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source output");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["SelectionAllowance"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 128);
    let mut writes = 0;
    let mut rejected = 0;
    for case in cases {
        let revision_before = case["RevisionBefore"].as_i64().unwrap();
        let revision_after = case["RevisionAfter"].as_i64().unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: revision_before,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
        let result = apply_room_and_diamond(
            &snapshot,
            &before,
            case["Now"].as_i64().unwrap(),
            case["HasRoom"].as_bool().unwrap(),
            case["BlackDiamond"].as_bool().unwrap(),
        );
        if case["Rejected"].as_bool().unwrap() {
            assert!(
                result.is_err(),
                "actual allowance rejection {}",
                case["Name"]
            );
            assert_eq!(before, expected);
            assert_eq!(revision_before, revision_after);
            rejected += 1;
        } else {
            let (actual, attempted) = result.unwrap();
            assert_eq!(
                actual.state().unwrap(),
                expected.state().unwrap(),
                "actual allowance physical state {}",
                case["Name"]
            );
            assert_eq!(
                attempted,
                revision_after > revision_before,
                "actual SQL allowance boundary {}",
                case["Name"]
            );
            if attempted {
                writes += 1;
            } else {
                assert_eq!(
                    actual, before,
                    "source discards normalized fatigue on allowance early return"
                );
            }
            assert_eq!(
                actual.state().unwrap()["inventory"],
                before.state().unwrap()["inventory"]
            );
        }
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "allowance never edits launch configuration, contract or account authority"
        );
    }
    assert_eq!(rejected, 17);
    assert!(writes > 30);
    println!(
        "NATIVE_SELECTION_ALLOWANCE_CSHARP_PASS cases={} attempted={} rejected={} room+diamond=independent parked=source spent=source normalization=source configuration=unchanged",
        cases.len(),
        writes,
        rejected
    );
}
