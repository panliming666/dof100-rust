use dof100_native_host::{
    selection_fragments::collect_legacy_fragments,
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;

#[test]
#[ignore = "actual C# legacy fragment collection and atomic account/character commit; GitHub Actions only"]
fn actual_csharp_selection_legacy_fragment_collection_and_atomic_wallet() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let source = &source["Game"]["SelectionFragments"];
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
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
        let after: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
        let result = collect_legacy_fragments(&snapshot, &before, case["Now"].as_i64().unwrap());
        let delta = case["RevisionAfter"].as_i64().unwrap() - snapshot.revision;
        if case["Rejected"].as_bool().unwrap() {
            assert!(result.is_err(), "source rejection {}", case["Name"]);
            assert_eq!(before, after);
            assert_eq!(case["Globals"], case["AfterGlobals"]);
            assert_eq!(delta, 0);
            rejected += 1;
            continue;
        }
        let actual = result.unwrap();
        assert_eq!(
            actual.character.state().unwrap(),
            after.state().unwrap(),
            "physical character {}",
            case["Name"]
        );
        assert_eq!(
            actual.globals, case["AfterGlobals"],
            "atomic world {}",
            case["Name"]
        );
        assert_eq!(
            i64::from(actual.attempted),
            delta,
            "actual SQL write {}",
            case["Name"]
        );
        if !actual.attempted {
            assert_eq!(actual.character, before);
            assert_eq!(actual.globals, snapshot.globals);
        }
        writes += usize::from(actual.attempted);
    }
    assert_eq!(rejected, 1);
    assert!(writes > 15);
    println!(
        "NATIVE_SELECTION_FRAGMENTS_CSHARP_PASS cases={} writes={} rejected={} wallet+character=atomic outer-catch=source locks+slots+rollover=actual",
        cases.len(),
        writes,
        rejected
    );
}
