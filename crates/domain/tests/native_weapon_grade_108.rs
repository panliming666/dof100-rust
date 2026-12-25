use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::original_weapon_grade_102_metadata,
    native_weapon_grade_104::original_weapon_grade_104_metadata,
    native_weapon_grade_106::original_weapon_grade_106_metadata,
    native_weapon_grade_108::{
        original_weapon_grade_108_catalog, original_weapon_grade_108_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_108_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_108_catalog().collect();
    assert_eq!(rows.len(), 2610);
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
    assert_eq!(hash, 0x7845677f453405b0);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_108_metadata(row.template), Some(row));
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
        assert_eq!(original_mid_id_weapon_grade_metadata(row.template), None);
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(row.template),
            None
        );
        assert_eq!(original_weapon_grade_100_101_metadata(row.template), None);
        assert_eq!(original_weapon_grade_102_metadata(row.template), None);
        assert_eq!(original_weapon_grade_104_metadata(row.template), None);
        assert_eq!(original_weapon_grade_106_metadata(row.template), None);
    }
    assert_eq!(counts, [106, 34, 437, 1264, 265, 169, 335]);
}

#[test]
fn original_108_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (108000001, 3, 65, 45),
        (108000002, 3, 65, 45),
        (108040706, 0, 0, 0),
        (108000044, 6, 85, 45),
        (108000045, 6, 85, 45),
        (108000530, 0, 0, 0),
        (108000531, 0, 0, 0),
    ] {
        assert_eq!(
            original_weapon_grade_108_metadata(template),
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
        106000001,
        108000000,
        108000003,
        108040707,
        109000001,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_108_metadata(template), None);
    }
}
