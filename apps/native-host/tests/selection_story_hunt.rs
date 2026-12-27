use dof100_native_host::{
    selection_story_hunt::{metadata, pending_hunt, resume_story_hunts, reward},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
fn load(name: &str) -> Value {
    let path = std::env::var(name).expect("actual pinned C# output");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
#[test]
#[ignore = "actual C# automatic story rewards across levels/jobs/branches; GitHub Actions only"]
fn actual_csharp_selection_story_hunt_complete_reward_definitions() {
    let source = load("CSHARP_ENTRY_METADATA_JSON");
    let data = &source["StoryHunt"];
    assert_eq!(
        data["Production"]["Commit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(metadata().unwrap(), data["Production"]);
    let checks = data["RewardChecks"].as_array().unwrap();
    assert_eq!(checks.len(), 1065);
    for case in checks {
        let row:CharacterRecord=serde_json::from_value(serde_json::json!({"Id":1,"AccountId":"story-hunt-metadata","Slot":0,"Name":"猎杀源","Level":case["Level"],"Job":case["Job"],"StateJson":serde_json::json!({"job":case["Job"],"level":case["Level"],"grow_type":case["Branch"]}).to_string()})).unwrap();
        let (gold, items) = reward(
            &row,
            u32::try_from(case["Quest"].as_u64().unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            case["Experience"], 0,
            "all three original automatic subquest rewards carry zero experience"
        );
        assert_eq!(u64::from(gold), case["Gold"].as_u64().unwrap());
        assert_eq!(
            serde_json::to_value(items.iter().map(|i| [i.0, i.1]).collect::<Vec<_>>()).unwrap(),
            case["Items"]
        );
    }
    println!(
        "NATIVE_SELECTION_STORY_HUNT_REWARDS_CSHARP_PASS checks={} levels=100 jobs=16 branches=16 source=no-xp no-choice=original",
        checks.len()
    );
}
#[test]
#[ignore = "actual C# selection story hunt retries, token capacity and physical SQL writes; GitHub Actions only"]
fn actual_csharp_selection_story_hunt_retry_and_transaction_plan() {
    let source = load("CSHARP_AUTH_SOURCE_JSON");
    let data = &source["Game"]["SelectionStoryHunt"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 96);
    let mut completed = 0;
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
        let now = case["Now"].as_i64().unwrap();
        let revision_after = case["RevisionAfter"].as_i64().unwrap();
        assert_eq!(
            u64::from(
                pending_hunt(
                    &before,
                    u32::try_from(case["Parent"].as_u64().unwrap()).unwrap()
                )
                .unwrap()
            ),
            case["Pending"].as_u64().unwrap(),
            "actual original PendingHunt {}",
            case["Name"]
        );
        let result = resume_story_hunts(&snapshot, &before, now);
        if case["Rejected"].as_bool().unwrap() {
            assert!(
                result.is_err(),
                "actual story hunt rejection {}",
                case["Name"]
            );
            assert_eq!(before, expected);
            assert_eq!(snapshot.revision, revision_after);
            rejected += 1;
        } else {
            let actual = result.unwrap();
            assert_eq!(actual.character.id, expected.id);
            assert_eq!(actual.character.level, expected.level);
            assert_eq!(actual.character.job, expected.job);
            assert_eq!(
                actual.character.state().unwrap(),
                expected.state().unwrap(),
                "actual physical story retry {}",
                case["Name"]
            );
            assert_eq!(
                serde_json::to_value(&actual.completed).unwrap(),
                case["Completed"]
            );
            assert_eq!(
                revision_after - snapshot.revision,
                actual.completed.len() as i64,
                "one original SQL commit per earned step {}",
                case["Name"]
            );
            if actual.completed.is_empty() {
                assert_eq!(
                    actual.character, before,
                    "pending/full/locked retries preserve exact source row"
                );
            }
            completed += actual.completed.len();
        }
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "the three zero-XP, non-shared steps preserve original account authority"
        );
    }
    assert_eq!(rejected, 3);
    assert!(completed > 20);
    println!(
        "NATIVE_SELECTION_STORY_HUNT_CSHARP_PASS cases={} completed={} rejected={} pending=actual capacity=actual quest-items=actual gold=source fixedpool=unchanged pruning=commit-only",
        cases.len(),
        completed,
        rejected
    );
}
