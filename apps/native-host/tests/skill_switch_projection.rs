use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    skill_switch_projection::{
        SkillSwitchCatalog, active_switch, can_put_on, inventory_body, prune_missing_on_commit,
    },
    store::CharacterRecord,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual pinned C# DropMissingSwitchItems before CommitCharacterState; GitHub Actions only"]
fn actual_csharp_switch_commit_prunes_only_missing_references() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["SkillSwitch"]["PruneCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 32);
    let mut retained = 0;
    let mut rewritten = 0;
    let mut rejected = 0;
    for case in cases {
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let old = before.state_json.clone();
        let next = case["Next"].clone();
        let actual = prune_missing_on_commit(&before, &next, case["Now"].as_i64().unwrap());
        assert_eq!(
            actual.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "source commit first-step exception {}",
            case["Name"]
        );
        if let Ok(actual) = actual {
            assert_eq!(
                actual, case["After"],
                "complete original commit reference pruning {}",
                case["Name"]
            );
            if case["Retained"].as_bool().unwrap() {
                assert_eq!(actual, next);
                retained += 1;
            } else {
                rewritten += 1;
            }
            match case["Variant"].as_u64().unwrap() {
                8..=17 | 25 | 27 | 29..=31 => assert_eq!(
                    actual, next,
                    "source presence is weaker than display eligibility {}",
                    case["Name"]
                ),
                22 => assert!(actual.get("skill_switch_cn").is_none()),
                23 => {
                    assert_eq!(actual["skill_switch_cn"]["Skill"], 38);
                    assert!(
                        actual["skill_switch_cn"]["Parts"]
                            .as_array()
                            .unwrap()
                            .is_empty()
                    );
                }
                _ => {}
            }
        } else {
            rejected += 1;
        }
        assert_eq!(before.state_json, old);
        assert_eq!(next, case["Next"]);
    }
    assert_eq!(rejected, 1);
    assert!(retained >= 16);
    assert!(rewritten >= 10);
    println!(
        "NATIVE_SWITCH_COMMIT_PRUNE_CSHARP_PASS cases=32 retained={retained} rewritten={rewritten} rejected={rejected} presence=actual fields=preserved all-cleared=source"
    );
}

#[test]
#[ignore = "actual pinned C# saved-loadout reader, live references and N1361; GitHub Actions only"]
fn actual_csharp_skill_switch_live_references_and_full_ui() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["SkillSwitch"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let bytes = serde_json::to_vec(&SkillSwitchCatalog::metadata().unwrap()).unwrap();
    let hash = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        hash,
        data["MetadataSha256"].as_str().unwrap(),
        "complete effective source indexes"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let before = row.state_json.clone();
        let loadout = active_switch(
            &row,
            case["Now"].as_i64().unwrap(),
            case["GrowthContract"].as_bool().unwrap(),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&loadout).unwrap(),
            case["Loadout"],
            "actual live saved references {}",
            case["Name"]
        );
        assert_eq!(
            row.state_json, before,
            "reading never rewrites a saved register"
        );
        assert_eq!(case["Unchanged"], true);
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), 1);
        let frame = STANDARD.decode(frames[0].as_str().unwrap()).unwrap();
        assert_eq!(frame[0], 0);
        assert_eq!(u16::from_le_bytes(frame[1..3].try_into().unwrap()), 1361);
        assert_eq!(
            inventory_body(&loadout).unwrap(),
            frame[16..],
            "original selected skill and ordered part updates {}",
            case["Name"]
        );
        match case["Variant"].as_u64().unwrap() {
            0 => assert_eq!(loadout.parts.len(), 0),
            1 => {
                assert_eq!(loadout.skill, 38);
                assert!(loadout.parts.is_empty());
            }
            2 => {
                assert_eq!(loadout.skill, 38);
                assert_eq!(loadout.parts.len(), 25);
            }
            3 | 4 => {
                assert_eq!(loadout.skill, 0);
                assert_eq!(loadout.parts.len(), 25);
            }
            5..=9 => assert_eq!(loadout.parts.len(), 24),
            10..=15 => {
                assert_eq!(loadout.skill, 0);
                assert!(loadout.parts.is_empty());
            }
            _ => unreachable!(),
        }
    }
    let wear = data["WearCases"].as_array().unwrap();
    assert!(wear.len() >= 4);
    for case in wear {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let active = case["GrowthContract"].as_bool().unwrap();
        assert_eq!(
            can_put_on(
                &row,
                case["Item"].as_i64().unwrap(),
                case["Slot"].as_i64().unwrap() as i32,
                active
            )
            .unwrap(),
            case["Allowed"].as_bool().unwrap(),
            "actual type22 minimum-level predicate {case}"
        );
        assert_eq!(case["Allowed"].as_bool().unwrap(), active);
    }
    let references = data["References"].as_array().unwrap();
    assert_eq!(references.len(), 16);
    let mut rejected = 0;
    for case in references {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let before = row.state_json.clone();
        let loadout = active_switch(
            &row,
            case["Now"].as_i64().unwrap(),
            case["GrowthContract"].as_bool().unwrap(),
        );
        assert_eq!(
            loadout.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "actual source reader exception {}",
            case["Name"]
        );
        if let Ok(loadout) = loadout {
            assert_eq!(
                serde_json::to_value(&loadout).unwrap(),
                case["Loadout"],
                "first occurrence, reference and saved-key semantics {}",
                case["Name"]
            );
            let frames = case["Frames"].as_array().unwrap();
            assert_eq!(frames.len(), 1);
            let frame = STANDARD.decode(frames[0].as_str().unwrap()).unwrap();
            assert_eq!(inventory_body(&loadout).unwrap(), frame[16..]);
        } else {
            rejected += 1;
            assert!(case["Frames"].as_array().unwrap().is_empty());
        }
        assert_eq!(row.state_json, before);
    }
    assert_eq!(rejected, 2);
    println!(
        "NATIVE_SKILL_SWITCH_CSHARP_PASS cases=16 references=16 type22-wear={} targets=25 metadata=complete read=source live=actual skill=retained-or-disabled stale=filtered N1361=exact",
        wear.len()
    );
}
