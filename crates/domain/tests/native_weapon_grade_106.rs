use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::original_weapon_grade_102_metadata,
    native_weapon_grade_104::original_weapon_grade_104_metadata,
    native_weapon_grade_106::{
        original_weapon_grade_106_catalog, original_weapon_grade_106_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_106_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_106_catalog().collect();
    assert_eq!(rows.len(), 2710);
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
    assert_eq!(hash, 0xf533765d0814c683);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_106_metadata(row.template), Some(row));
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
    }
    assert_eq!(counts, [110, 39, 449, 1300, 274, 205, 333]);
}

#[test]
fn original_106_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (106000001, 3, 65, 45),
        (106040147, 2, 20, 45),
        (106040149, 2, 30, 45),
        (106040151, 2, 40, 45),
        (106040727, 0, 0, 0),
        (106000044, 6, 85, 45),
        (106000045, 6, 85, 45),
        (106000527, 0, 0, 0),
        (106000528, 0, 0, 0),
    ] {
        assert_eq!(
            original_weapon_grade_106_metadata(template),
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
fn original_gaps_and_already_catalogued_quest_weapons_return_none() {
    for template in [
        0,
        27800,
        104000001,
        106000000,
        106000003,
        106040148,
        106040150,
        106040494,
        106040728,
        108000001,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_106_metadata(template), None);
    }
    for (template, rarity, level) in [(106040148, 2, 25), (106040150, 2, 35), (106040494, 1, 5)] {
        assert_eq!(
            original_weapon_grade_metadata(template).map(|r| (r.rarity, r.level, r.third_raw)),
            Some((rarity, level, 45))
        );
    }
}
