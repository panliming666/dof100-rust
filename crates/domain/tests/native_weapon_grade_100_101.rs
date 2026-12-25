use dof100_domain::{
    native_weapon_grade_100_101::{
        original_weapon_grade_100_101_catalog, original_weapon_grade_100_101_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_range_whole_table_fingerprint_and_scope() {
    let rows: Vec<_> = original_weapon_grade_100_101_catalog().collect();
    assert_eq!(rows.len(), 3721);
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
    assert_eq!(hash, 0x134f6b8f336f9346);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(
            original_weapon_grade_100_101_metadata(row.template),
            Some(row)
        );
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
        assert_eq!(original_mid_id_weapon_grade_metadata(row.template), None);
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(row.template),
            None
        );
    }
    assert_eq!(counts, [106, 44, 554, 1893, 288, 464, 372]);
}

#[test]
fn raw_zero_and_original_sixth_rarity_are_not_rewritten() {
    for (template, rarity, level, third_raw) in [
        (100330146, 3, 0, 35),
        (100330150, 3, 0, 38),
        (100330155, 3, 0, 39),
        (100330185, 3, 70, 35),
        (101040717, 0, 0, 0),
        (101040727, 0, 0, 0),
        (101501192, 4, 70, 45),
        (101000027, 6, 85, 45),
        (101000028, 6, 85, 45),
    ] {
        assert_eq!(
            original_weapon_grade_100_101_metadata(template),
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
fn absent_rows_do_not_gain_metadata_by_id_prefix() {
    for template in [
        0,
        27800,
        835003,
        2747842,
        100330145,
        101501191,
        101501193,
        102000001,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_100_101_metadata(template), None);
    }
}
