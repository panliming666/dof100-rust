use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::original_weapon_grade_102_metadata,
    native_weapon_grade_104::{
        original_weapon_grade_104_catalog, original_weapon_grade_104_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_104_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_104_catalog().collect();
    assert_eq!(rows.len(), 2535);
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
    assert_eq!(hash, 0x3dd5d41bb1069136);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_104_metadata(row.template), Some(row));
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
        assert_eq!(original_mid_id_weapon_grade_metadata(row.template), None);
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(row.template),
            None
        );
        assert_eq!(original_weapon_grade_100_101_metadata(row.template), None);
        assert_eq!(original_weapon_grade_102_metadata(row.template), None);
    }
    assert_eq!(counts, [104, 33, 469, 1269, 268, 64, 328]);
}

#[test]
fn original_104_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (104000001, 3, 65, 45),
        (104000002, 3, 65, 45),
        (104040790, 0, 0, 0),
        (104000046, 6, 85, 45),
        (104000047, 6, 85, 45),
        (104000580, 0, 0, 0),
        (104000581, 0, 0, 0),
    ] {
        assert_eq!(
            original_weapon_grade_104_metadata(template),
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
fn original_gaps_and_other_catalogues_return_none() {
    for template in [
        0,
        27800,
        102030225,
        104000000,
        104000003,
        104040791,
        106000001,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_104_metadata(template), None);
    }
}
