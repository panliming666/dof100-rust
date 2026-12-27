use dof100_native_host::{
    selection_sync::{shared_quest_ids, story_quest_ids, synchronize_account_quests},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
use std::collections::BTreeSet;
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source output");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["Game"]["SelectionSync"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    source
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
#[test]
#[ignore = "actual dynamically merged C# shared and story quest catalogues; GitHub Actions only"]
fn actual_csharp_selection_account_sync_complete_catalogue() {
    let source = source();
    let metadata = &source["Game"]["SelectionSync"]["Metadata"];
    let ids = |key: &str| -> BTreeSet<u32> {
        metadata[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| u32::try_from(v.as_u64().unwrap()).unwrap())
            .collect()
    };
    let shared = shared_quest_ids().unwrap();
    let books = story_quest_ids().unwrap();
    assert_eq!(shared, ids("SharedQuests"));
    assert_eq!(books, ids("StoryQuests"));
    assert!(!shared.is_empty());
    assert!(!books.is_empty());
    for (name, first, count) in [
        ("TreeReceipts", 9758, 2),
        ("NeoReceipts", 8891, 3),
        ("SanctuaryReceipts", 17000, 5),
    ] {
        let rules = metadata[name].as_array().unwrap();
        assert_eq!(rules.len(), count);
        for (index, rule) in rules.iter().enumerate() {
            assert_eq!(rule["Quest"].as_u64().unwrap(), first + index as u64);
            assert_eq!(rule["Bit"].as_u64().unwrap(), 1 << index);
        }
    }
    println!(
        "NATIVE_SELECTION_SYNC_CATALOGUE_CSHARP_PASS shared={} story={} receipts=10 merged=actual",
        shared.len(),
        books.len()
    );
}
#[test]
#[ignore = "actual C# SyncAccountQuests physical SQL writes, receipts, books and hunt edge cases; GitHub Actions only"]
fn actual_csharp_selection_account_sync_physical_plan_and_commit_boundary() {
    let source = source();
    let cases = source["Game"]["SelectionSync"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 52);
    let mut writes = 0;
    let mut rejected = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: case["RevisionBefore"].as_i64().unwrap(),
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let before = row(&case["Before"]);
        let expected = row(&case["After"]);
        let revision_before = case["RevisionBefore"].as_i64().unwrap();
        let revision_after = case["RevisionAfter"].as_i64().unwrap();
        let result = synchronize_account_quests(&snapshot, &before, case["Now"].as_i64().unwrap());
        if case["Rejected"].as_bool().unwrap() {
            assert!(result.is_err(), "actual source rejection {}", case["Name"]);
            assert_eq!(before, expected);
            assert_eq!(revision_before, revision_after);
            rejected += 1;
        } else {
            let (actual, attempted) = result.unwrap();
            assert_eq!(actual.id, expected.id);
            assert_eq!(actual.level, expected.level);
            assert_eq!(actual.job, expected.job);
            assert_eq!(
                actual.state().unwrap(),
                expected.state().unwrap(),
                "actual physical sync {}",
                case["Name"]
            );
            assert_eq!(
                attempted,
                revision_after > revision_before,
                "actual SQL commit boundary {}",
                case["Name"]
            );
            if attempted {
                writes += 1;
            } else {
                assert_eq!(actual, before, "source early return retains exact row");
            }
            assert_eq!(
                actual.state().unwrap()["inventory"],
                before.state().unwrap()["inventory"],
                "synchronization never copies temporary fixed-material rows"
            );
        }
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "source sync does not mutate account receipt authority"
        );
    }
    assert_eq!(rejected, 4);
    assert!(writes > 20);
    println!(
        "NATIVE_SELECTION_SYNC_CSHARP_PASS cases={} attempted={} rejected={} order=roster,receipts,books hunts=source pruning=commit-only physical=actual",
        cases.len(),
        writes,
        rejected
    );
}
