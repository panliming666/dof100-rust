use dof100_domain::{
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_metadata,
    native_weapon_grade_seven_digit::{
        original_seven_digit_weapon_grade_catalog, original_seven_digit_weapon_grade_metadata,
    },
};

#[test]
fn original_seven_digit_table_complete_fingerprint_and_disjoint_scope() {
    let rows: Vec<_> = original_seven_digit_weapon_grade_catalog().collect();
    assert_eq!(rows.len(), 825);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    let hash = rows
        .iter()
        .flat_map(|row| [row.template, row.rarity, row.level, row.third_raw])
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(hash, 0x813e631daefd2a00);
    let mut counts = [0; 6];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(row.template),
            Some(row)
        );
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
        assert_eq!(original_mid_id_weapon_grade_metadata(row.template), None);
    }
    assert_eq!(counts, [4, 37, 518, 265, 1, 0]);
}

#[test]
fn actual_source_zero_and_varying_levels_remain_exact() {
    for (template, rarity, level, third_raw) in [
        (2200000, 2, 0, 0),
        (2200002, 2, 0, 0),
        (2200102, 2, 10, 45),
        (2200114, 2, 70, 45),
        (2211102, 2, 10, 48),
        (2747712, 3, 50, 38),
        (2747717, 3, 60, 38),
        (2747842, 3, 80, 28),
    ] {
        assert_eq!(
            original_seven_digit_weapon_grade_metadata(template),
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
        39399,
        835003,
        2199999,
        2200003,
        2200101,
        2200115,
        2747843,
        100330146,
        u32::MAX,
    ] {
        assert_eq!(original_seven_digit_weapon_grade_metadata(template), None);
    }
}
