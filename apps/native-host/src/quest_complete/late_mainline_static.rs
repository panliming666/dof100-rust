//! Detached, fixed public source numeric witness only. Not a runtime catalog.
use super::*;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Witness {
    source_commit: String,
    source_reward_blob: String,
    gold_table_sha256: String,
    #[serde(rename = "GoldTable85")]
    gold_table85: i32,
    quests: BTreeMap<u32, Option<Reward>>,
}

#[test]
fn fixed_late_mainline_prefix_reward_math_only() {
    let witness: Witness = serde_json::from_slice(include_bytes!(
        "../../resources/native-entry/ordinary-late-mainline-85-prefix-static.json"
    ))
    .unwrap();
    assert_eq!(
        witness.source_commit,
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        witness.source_reward_blob,
        "4dedd8123891b01720a86eb464bfce81cffe6690"
    );
    let existing = catalog().unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&existing.gold_table).unwrap())
        ),
        witness.gold_table_sha256
    );
    assert_eq!(existing.gold_table[85], witness.gold_table85);
    assert_eq!(witness.gold_table85, 7344);
    let ids = [3875, 3876, 3877, 3881, 3882, 3883];
    assert_eq!(witness.quests.keys().copied().collect::<Vec<_>>(), ids);
    let quests = NativeQuestCatalog::pinned().unwrap();
    for id in ids {
        assert!(quests.knows_quest(id));
    }
    for alternate in [3870, 3871, 3872, 3873, 3874] {
        assert!(quests.requirements_state(3875, &BTreeSet::from([alternate])));
    }
    assert!(!quests.requirements_state(3875, &BTreeSet::new()));
    for (id, prev) in [
        (3876, 3875),
        (3877, 3876),
        (3881, 3877),
        (3882, 3881),
        (3883, 3882),
    ] {
        assert!(quests.requirements_state(id, &BTreeSet::from([prev])));
        assert!(!quests.requirements_state(id, &BTreeSet::new()));
    }
    let detached = Rewards {
        source_commit: witness.source_commit,
        quests: witness.quests,
        exp_table: vec![],
        gold_table: existing.gold_table.clone(),
        item_cats: BTreeMap::new(),
    };
    for level in [85, 86, 90, 100] {
        let row = CharacterRecord {
            id: 1,
            account_id: "detached".into(),
            slot: 0,
            name: "fixture".into(),
            level,
            job: 0,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        for id in ids {
            let raw = detached.quests.get(&id).unwrap().as_ref().unwrap();
            assert_eq!((raw.lv, raw.ign, raw.epic, raw.gold), (85, 0, 1, 0));
            assert!(raw.fix.is_empty() && raw.sel.is_empty());
            let expected_raw = if matches!(id, 3882 | 3883) {
                710417
            } else {
                1977444
            };
            assert_eq!(raw.exp, expected_raw);
            let result = resolve(&detached, &row, id, u16::MAX).unwrap().unwrap();
            assert_eq!(
                result.exp,
                if level == 100 {
                    expected_raw
                } else {
                    4 * expected_raw
                }
            );
            assert_eq!(result.gold, 7344);
            assert!(result.items.is_empty());
        }
    }
}
