use dof100_domain::native_title_count_metadata::{
    title_count_source_metadata, title_count_source_rows,
};
use std::collections::BTreeMap;

fn fold(hash: &mut u64, bytes: [u8; 4]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn all_72_explicit_positive_count_rows_match_source() {
    let rows = title_count_source_rows();
    assert_eq!(rows.len(), 72);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].title_quest < pair[1].title_quest)
    );
    let mut hash = 0xcbf29ce484222325;
    let mut levels = BTreeMap::new();
    for row in rows {
        assert_eq!(title_count_source_metadata(row.title_quest), Some(row));
        assert!(row.source_goal_count > 0);
        *levels.entry(row.source_minimum_level).or_insert(0) += 1;
        for field in [
            row.title_quest,
            u32::from(row.source_minimum_level),
            row.source_goal_count,
        ] {
            fold(&mut hash, field.to_le_bytes());
        }
    }
    assert_eq!(
        levels,
        BTreeMap::from([(10, 45), (35, 3), (90, 2), (95, 10), (100, 12)])
    );
    assert_eq!(hash, 0x3ba9959d896ad7a7);
}

#[test]
fn exact_potion_action_and_ordinary_title_goal_numbers() {
    for (id, level, count) in [
        (6532, 10, 10000),
        (6575, 10, 1000),
        (6576, 10, 1000),
        (6578, 10, 500),
        (6579, 10, 500),
        (6592, 35, 5),
        (6595, 10, 1),
        (7003, 95, 30),
        (8919, 90, 30),
        (8729, 100, 15),
    ] {
        let row = title_count_source_metadata(id).unwrap();
        assert_eq!(
            (row.source_minimum_level, row.source_goal_count),
            (level, count)
        );
    }
}

#[test]
fn non_count_and_unknown_rows_not_inferred_as_one_unit_objectives() {
    for id in [
        0,
        6501,
        6511,
        6565,
        6566,
        6567,
        6568,
        6580,
        6581,
        6582,
        6583,
        6585,
        6586,
        6587,
        6588,
        6761,
        6762,
        7027,
        8925,
        u32::MAX,
    ] {
        assert_eq!(title_count_source_metadata(id), None);
    }
}
