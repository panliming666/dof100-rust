use dof100_domain::native_adventure_challenge_metadata::{
    adventure_challenge_source_metadata, adventure_challenge_source_rows,
};
use std::collections::{BTreeMap, BTreeSet};

fn fold(hash: &mut u64, data: &[u8]) {
    for byte in data {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn complete_original_178_declarations_preserve_source_order_and_raw_values() {
    let rows = adventure_challenge_source_rows();
    assert_eq!(rows.len(), 178);
    let mut ids = BTreeSet::new();
    let mut categories = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    let mut nonempty_conditions = 0;
    let mut nonempty_requires = 0;
    let mut fingerprint = 0xcbf29ce484222325;
    for (ordinal, row) in rows.iter().enumerate() {
        assert!(ids.insert(row.id));
        categories.insert(row.category);
        kinds.insert(row.kind);
        assert_eq!(
            adventure_challenge_source_metadata(row.id),
            Some((ordinal, row))
        );
        if !row.conditions.is_empty() {
            nonempty_conditions += 1;
        }
        if !row.requires.is_empty() {
            nonempty_requires += 1;
        }
        for field in [ordinal as u32, row.id, row.category, row.kind.len() as u32] {
            fold(&mut fingerprint, &field.to_le_bytes());
        }
        fold(&mut fingerprint, row.kind.as_bytes());
        fold(&mut fingerprint, &row.goal.to_le_bytes());
        fold(&mut fingerprint, &row.main.to_le_bytes());
        fold(&mut fingerprint, &row.sub.to_le_bytes());
        for list in [row.conditions, row.requires] {
            fold(&mut fingerprint, &(list.len() as u32).to_le_bytes());
            for &field in list {
                fold(&mut fingerprint, &field.to_le_bytes());
            }
        }
        fold(&mut fingerprint, &row.emotion.to_le_bytes());
    }
    assert_eq!(categories.len(), 81);
    assert_eq!(kinds.len(), 30);
    assert_eq!(nonempty_conditions, 67);
    assert_eq!(nonempty_requires, 14);
    // Independently parsed from the pinned C# array, excluding Item/Quantity.
    assert_eq!(fingerprint, 0x9f1a6552e069d2cc);
}

#[test]
fn source_ordered_conditions_and_five_mood_id_declarations_are_exact() {
    let rows = adventure_challenge_source_rows();
    let moods: BTreeMap<_, _> = rows
        .iter()
        .filter(|row| row.emotion != 0)
        .map(|row| (row.id, row.emotion))
        .collect();
    assert_eq!(
        moods,
        BTreeMap::from([(4, 35), (43, 37), (57, 38), (60, 36), (250, 34)])
    );
    let (idx, first) = adventure_challenge_source_metadata(203).unwrap();
    let (after_idx, after) = adventure_challenge_source_metadata(204).unwrap();
    assert_eq!(after_idx, idx + 1);
    assert_eq!(first.conditions, [100000177, 100000176]);
    assert_eq!(after.conditions, [100000176, 100000177]);
    assert_eq!((first.main, first.sub), (-1, 2));
    let (_, required) = adventure_challenge_source_metadata(221).unwrap();
    assert_eq!(required.requires, [219, 220]);
    let (_, honor) = adventure_challenge_source_metadata(70).unwrap();
    assert_eq!((honor.goal, honor.main), (20000, 25000));
}

#[test]
fn unknown_source_ids_do_not_create_metadata_or_mood() {
    for id in [0, 10, 12, 38, 42, 10021, u32::MAX] {
        assert!(adventure_challenge_source_metadata(id).is_none());
    }
}
