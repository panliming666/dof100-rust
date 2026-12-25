use dof100_domain::{
    native_weapon_grade_legacy::{
        original_legacy_weapon_grade_catalog, original_legacy_weapon_grade_metadata,
    },
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
};

#[test]
fn full_source_catalogue_matches_independent_numeric_fingerprint() {
    let rows: Vec<_> = original_legacy_weapon_grade_catalog().collect();
    assert_eq!(rows.len(), 3125);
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
    assert_eq!(hash, 0x38324b7c0d2435ce);
    let mut rarity_counts = [0; 6];
    for row in rows {
        rarity_counts[row.rarity as usize] += 1;
        assert_eq!(
            original_legacy_weapon_grade_metadata(row.template),
            Some(row)
        );
        assert_eq!(original_weapon_grade_metadata(row.template), None);
    }
    assert_eq!(rarity_counts, [468, 509, 1104, 663, 311, 70]);
}

#[test]
fn original_samples_keep_rarity_level_and_raw_third_separate() {
    for (template, rarity, level, third_raw) in [
        (29000, 0, 1, 48),
        (29082, 3, 40, 45),
        (29679, 3, 40, 42),
        (29800, 0, 10, 48),
        (31000, 0, 1, 45),
        (33105, 5, 0, 45),
        (35000, 0, 1, 45),
        (37600, 0, 1, 38),
        (39382, 3, 40, 48),
        (39399, 2, 50, 48),
    ] {
        assert_eq!(
            original_legacy_weapon_grade_metadata(template),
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
fn original_gaps_and_prior_catalogue_do_not_invent_metadata() {
    for template in [
        0,
        27800,
        28999,
        29161,
        29738,
        30316,
        34305,
        35115,
        37714,
        39349,
        39400,
        500000,
        102030225,
        u32::MAX,
    ] {
        assert_eq!(original_legacy_weapon_grade_metadata(template), None);
    }
    assert!(original_weapon_grade_metadata(27800).is_some());
    assert!(original_weapon_grade_metadata(102030225).is_some());
}
