use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    skill_switch_projection::{SkillSwitchCatalog, active_switch, inventory_body},
    store::CharacterRecord,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual pinned C# saved-loadout reader, live references and N1361; GitHub Actions only"]
fn actual_csharp_skill_switch_live_references_and_full_ui() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source");
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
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
    println!(
        "NATIVE_SKILL_SWITCH_CSHARP_PASS cases=16 targets=25 metadata=complete read=source live=actual skill=retained-or-disabled stale=filtered N1361=exact"
    );
}
