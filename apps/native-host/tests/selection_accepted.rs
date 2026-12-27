use dof100_native_host::{
    selection_accepted::{automatic_subquests, reconcile_accepted},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
use std::collections::BTreeSet;
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["Game"]["SelectionAccepted"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    source
}
#[test]
#[ignore = "actual C# complete set of C4 automatic appends and special accept hooks; GitHub Actions only"]
fn actual_csharp_selection_accepted_automatic_append_scope() {
    let source = source();
    let rules = source["Game"]["SelectionAccepted"]["PotentialAppends"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 74);
    let mut ids = BTreeSet::new();
    for rule in rules {
        ids.insert(u32::try_from(rule["Quest"].as_u64().unwrap()).unwrap());
        for flag in ["Chalice", "Faction", "Pet"] {
            assert_eq!(
                rule[flag], false,
                "automatic C4 children must not bypass manual accept side effects {} {flag}",
                rule["Quest"]
            );
        }
    }
    assert_eq!(automatic_subquests().unwrap(), ids);
    println!(
        "NATIVE_SELECTION_ACCEPTED_SCOPE_CSHARP_PASS automatic={} chalice+faction+pet=no-overlap catalogue=actual",
        rules.len()
    );
}
#[test]
#[ignore = "actual C# C4 append and effective accepted as separate commits; GitHub Actions only"]
fn actual_csharp_selection_accepted_two_commit_physical_stages() {
    let source = source();
    let cases = source["Game"]["SelectionAccepted"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 32);
    let mut two = 0;
    let mut writes = 0;
    let mut rejected = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: case["RevisionBefore"].as_i64().unwrap(),
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
        let appended: CharacterRecord =
            serde_json::from_value(case["AfterAppend"].clone()).unwrap();
        let result = reconcile_accepted(&snapshot, &before, case["Now"].as_i64().unwrap());
        let final_revision = case["RevisionAfter"].as_i64().unwrap();
        if case["Rejected"].as_bool().unwrap() {
            assert!(result.is_err(), "actual source rejection {}", case["Name"]);
            assert_eq!(before, expected);
            assert_eq!(snapshot.revision, final_revision);
            rejected += 1;
        } else {
            let actual = result.unwrap();
            assert_eq!(
                actual.appended.state().unwrap(),
                appended.state().unwrap(),
                "actual first-commit physical row {}",
                case["Name"]
            );
            assert_eq!(
                actual.character.state().unwrap(),
                expected.state().unwrap(),
                "actual second-commit physical row {}",
                case["Name"]
            );
            assert_eq!(
                actual.committed,
                [
                    case["Appended"].as_bool().unwrap(),
                    case["RetainedChanged"].as_bool().unwrap()
                ]
            );
            assert_eq!(
                case["RevisionAppend"].as_i64().unwrap() - snapshot.revision,
                i64::from(actual.committed[0])
            );
            assert_eq!(
                final_revision - case["RevisionAppend"].as_i64().unwrap(),
                i64::from(actual.committed[1])
            );
            writes += actual.committed.iter().filter(|v| **v).count();
            two += usize::from(actual.committed == [true, true]);
            if actual.committed == [false, false] {
                assert_eq!(actual.character, before);
            }
            assert_eq!(
                actual.character.state().unwrap()["inventory"],
                before.state().unwrap()["inventory"],
                "C4 automatic append does not invent manual-accept gifts"
            );
        }
        assert_eq!(case["Globals"], case["AfterGlobals"]);
    }
    assert_eq!(rejected, 3);
    assert!(two >= 3);
    assert!(writes > 15);
    println!(
        "NATIVE_SELECTION_ACCEPTED_CSHARP_PASS cases={} commits={} double={} rejected={} append+retain=separate physical=per-stage pet-retention=source pruning=per-commit",
        cases.len(),
        writes,
        two,
        rejected
    );
}
