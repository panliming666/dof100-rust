use dof100_domain::native_quest_object_metadata::{QUEST_OBJECT_METADATA, quest_object_metadata};
use std::collections::BTreeSet;

#[test]
fn complete_original_catalog_preserves_order_and_raw_fields() {
    let mut keys = BTreeSet::new();
    let mut quests = BTreeSet::new();
    let mut hash = 0xcbf29ce484222325u64;
    for row in &QUEST_OBJECT_METADATA {
        assert!(keys.insert((row.dungeon, row.map, row.code)));
        quests.insert(row.quest);
        assert_eq!(
            quest_object_metadata(row.dungeon, row.map, row.code),
            Some(row)
        );
        for value in [
            row.dungeon,
            row.map,
            row.code,
            row.quest,
            row.declared_quantity,
            u32::from(row.raw_flag),
        ] {
            for byte in value.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
    }
    assert_eq!(keys.len(), 82);
    assert_eq!(quests.len(), 17);
    assert_eq!(
        QUEST_OBJECT_METADATA
            .iter()
            .filter(|row| row.raw_flag)
            .count(),
        21
    );
    assert_eq!(hash, 0xc4d2e4b5a67a2ada);
}

#[test]
fn original_composite_key_distinguishes_exact_placements() {
    let row = quest_object_metadata(61, 76331, 109001851).unwrap();
    assert_eq!(
        (row.quest, row.declared_quantity, row.raw_flag),
        (3425, 1, false)
    );
    let row = quest_object_metadata(84, 92391, 8963).unwrap();
    assert_eq!(
        (row.quest, row.declared_quantity, row.raw_flag),
        (3545, 6, true)
    );
    let row = quest_object_metadata(84, 92391, 8453).unwrap();
    assert_eq!(
        (row.quest, row.declared_quantity, row.raw_flag),
        (3545, 4, true)
    );
    let row = quest_object_metadata(102, 76536, 16120).unwrap();
    assert_eq!(
        (row.quest, row.declared_quantity, row.raw_flag),
        (3738, 5, false)
    );
}

#[test]
fn missing_composite_key_returns_none_without_fallback() {
    assert_eq!(quest_object_metadata(61, 76330, 109001851), None);
    assert_eq!(quest_object_metadata(84, 92390, 8963), None);
    assert_eq!(quest_object_metadata(0, 92391, 8963), None);
    assert_eq!(quest_object_metadata(0, 0, 0), None);
}
