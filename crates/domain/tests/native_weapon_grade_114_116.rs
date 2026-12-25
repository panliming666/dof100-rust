use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
    native_weapon_grade_102::original_weapon_grade_102_metadata,
    native_weapon_grade_104::original_weapon_grade_104_metadata,
    native_weapon_grade_106::original_weapon_grade_106_metadata,
    native_weapon_grade_108::original_weapon_grade_108_metadata,
    native_weapon_grade_109::original_weapon_grade_109_metadata,
    native_weapon_grade_114_116::{
        original_weapon_grade_114_116_catalog, original_weapon_grade_114_116_metadata,
    },
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_metadata,
};

#[test]
fn original_114_116_closed_table_complete_and_disjoint() {
    let rows: Vec<_> = original_weapon_grade_114_116_catalog().collect();
    assert_eq!(rows.len(), 2340);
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
    assert_eq!(hash, 0x4fa3938f8ac300e4);
    let mut counts = [0; 7];
    let mut group_counts = [0; 2];
    for row in rows {
        counts[row.rarity as usize] += 1;
        match row.template / 1_000_000 {
            114 => group_counts[0] += 1,
            116 => group_counts[1] += 1,
            _ => panic!("unexpected source scope"),
        }
        assert_eq!(
            original_weapon_grade_114_116_metadata(row.template),
            Some(row)
        );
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
        assert_eq!(original_weapon_grade_109_metadata(row.template), None);
    }
    assert_eq!(counts, [263, 153, 207, 943, 288, 90, 396]);
    assert_eq!(group_counts, [1287, 1053]);
}

#[test]
fn original_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (114000000, 0, 1, 45),
        (114000134, 3, 80, 45),
        (114030275, 0, 0, 0),
        (116000001, 0, 3, 45),
        (116601516, 3, 95, 45),
        (114000098, 6, 85, 45),
        (114000099, 6, 85, 45),
        (114000256, 0, 0, 0),
        (114000257, 0, 0, 0),
    ] {
        assert_eq!(
            original_weapon_grade_114_116_metadata(template),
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
        109000001,
        113999999,
        114030276,
        115000000,
        116000000,
        116601517,
        400990031,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_114_116_metadata(template), None);
    }
}
