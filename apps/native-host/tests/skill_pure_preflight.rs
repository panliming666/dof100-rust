//! Local-only natural skill display preflight on synthetic inputs.
use dof100_domain::native_level_progression::natural_points_for_level;
use dof100_native_host::{
    skills::{NativeTpCatalog, skill19_body},
    store::CharacterRecord,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
fn ordinary_natural_skill_panel_pure_preflight() {
    let catalog = NativeTpCatalog::pinned().unwrap();
    let mut digest = Sha256::new();
    let mut cases = 0;
    for job in [0, 9] {
        for level in [1, 49, 50, 51, 99, 100] {
            let row = CharacterRecord {
                id: 1,
                account_id: "synthetic".into(),
                slot: 0,
                favorite_slot: 0,
                name: "Local".into(),
                level,
                job,
                state_json: json!({
                    "level": level,
                    "grow_type": 0,
                    "skills": [],
                    "sp_spent": 0,
                    "completed_quests": []
                })
                .to_string(),
                other: BTreeMap::new(),
            };
            let original = row.state_json.clone();
            assert_eq!(
                i32::from(natural_points_for_level(level).unwrap().tp),
                (i32::from(level) - 49).max(0)
            );
            digest.update(skill19_body(&row, catalog, false).unwrap());
            assert_eq!(row.state_json, original);
            cases += 1;
        }
    }
    println!(
        "NATIVE_SKILL_PURE_PREFLIGHT_PASS cases={cases} sha256={:x} read-only=true no-db=true",
        digest.finalize()
    );
}
