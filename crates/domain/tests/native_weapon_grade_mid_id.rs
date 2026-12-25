use dof100_domain::{
    native_weapon_grade_legacy::original_legacy_weapon_grade_metadata,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::{
        original_mid_id_weapon_grade_catalog, original_mid_id_weapon_grade_metadata,
    },
};

#[test]
fn original_mid_id_catalogue_has_exact_members_and_raw_fingerprint() {
    let rows: Vec<_> = original_mid_id_weapon_grade_catalog().collect();
    assert_eq!(rows.len(), 2528);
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
    assert_eq!(hash, 0x187e60a06febb499);
    for row in rows {
        assert_eq!(row.rarity, 5);
        assert_eq!(
            original_mid_id_weapon_grade_metadata(row.template),
            Some(row)
        );
        assert_eq!(original_weapon_grade_metadata(row.template), None);
        assert_eq!(original_legacy_weapon_grade_metadata(row.template), None);
    }
}

#[test]
fn source_keeps_zero_and_nonzero_levels_without_grade_or_third_column_inference() {
    for (template, rarity, level, third_raw) in [
        (500000, 5, 0, 45),
        (500143, 5, 70, 45),
        (505000, 5, 70, 45),
        (540000, 5, 0, 48),
        (545004, 5, 70, 48),
        (560000, 5, 0, 48),
        (785004, 5, 70, 45),
        (800001, 5, 0, 45),
        (835003, 5, 70, 38),
    ] {
        assert_eq!(
            original_mid_id_weapon_grade_metadata(template),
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
fn gaps_and_outside_ranges_never_receive_grade_five_by_default() {
    for template in [
        0,
        27800,
        39399,
        499999,
        500144,
        505013,
        515009,
        540050,
        800000,
        835004,
        2200000,
        u32::MAX,
    ] {
        assert_eq!(original_mid_id_weapon_grade_metadata(template), None);
    }
}
