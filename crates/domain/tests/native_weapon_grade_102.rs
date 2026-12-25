use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::{
        original_weapon_grade_102_catalog, original_weapon_grade_102_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_102_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_102_catalog().collect();
    assert_eq!(rows.len(), 2496);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    let hash = rows
        .iter()
        .flat_map(|r| [r.template, r.rarity, r.level, r.third_raw])
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(hash, 0xdf5f7882d594dd30);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_102_metadata(row.template), Some(row));
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
        assert_eq!(original_mid_id_weapon_grade_metadata(row.template), None);
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(row.template),
            None
        );
        assert_eq!(original_weapon_grade_100_101_metadata(row.template), None);
    }
    assert_eq!(counts, [102, 34, 393, 1265, 272, 106, 324]);
}

#[test]
fn original_102_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (102000001, 3, 65, 48),
        (102000002, 3, 65, 48),
        (102000026, 2, 70, 48),
        (102030223, 2, 15, 48),
        (102030224, 2, 20, 48),
        (102030226, 2, 30, 48),
        (102030228, 2, 40, 48),
        (102040760, 0, 0, 0),
        (102040767, 0, 0, 0),
        (102000056, 6, 85, 48),
        (102000057, 6, 85, 48),
    ] {
        assert_eq!(
            original_weapon_grade_102_metadata(template),
            Some(OriginalWeaponGradeMetadata {
                template,
                rarity,
                level,
                third_raw
            })
        );
    }
}

#[test]
fn prior_quest_weapon_rows_and_unknown_gaps_are_not_repeated() {
    for template in [
        0,
        27800,
        102000000,
        102000003,
        102030225,
        102030227,
        102040758,
        102040768,
        104000001,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_102_metadata(template), None);
    }
    assert_eq!(
        original_weapon_grade_metadata(102030225).map(|r| (r.rarity, r.level, r.third_raw)),
        Some((2, 25, 48))
    );
    assert_eq!(
        original_weapon_grade_metadata(102030227).map(|r| (r.rarity, r.level, r.third_raw)),
        Some((2, 35, 48))
    );
}
