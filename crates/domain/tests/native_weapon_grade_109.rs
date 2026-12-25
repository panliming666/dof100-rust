use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::original_weapon_grade_102_metadata,
    native_weapon_grade_104::original_weapon_grade_104_metadata,
    native_weapon_grade_106::original_weapon_grade_106_metadata,
    native_weapon_grade_108::original_weapon_grade_108_metadata,
    native_weapon_grade_109::{
        original_weapon_grade_109_catalog, original_weapon_grade_109_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_109_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_109_catalog().collect();
    assert_eq!(rows.len(), 1846);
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
    assert_eq!(hash, 0x7fcbb836fb138b7c);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_109_metadata(row.template), Some(row));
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
        assert_eq!(original_weapon_grade_108_metadata(row.template), None);
    }
    assert_eq!(counts, [93, 40, 235, 944, 202, 93, 239]);
}

#[test]
fn original_109_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (109000001, 3, 65, 45),
        (109040034, 2, 20, 45),
        (109040036, 2, 30, 45),
        (109040038, 2, 40, 45),
        (109040482, 0, 0, 0),
        (109000042, 6, 85, 45),
        (109000043, 6, 85, 45),
        (109000498, 0, 0, 0),
        (109000499, 0, 0, 0),
    ] {
        assert_eq!(
            original_weapon_grade_109_metadata(template),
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
        108000001,
        109000000,
        109000003,
        109040035,
        109040037,
        109040483,
        114000000,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_109_metadata(template), None);
    }
    for (template, level) in [(109040035, 25), (109040037, 35)] {
        assert_eq!(
            original_weapon_grade_metadata(template).map(|r| (r.rarity, r.level, r.third_raw)),
            Some((2, level, 45))
        );
    }
}
