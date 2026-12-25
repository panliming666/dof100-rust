use dof100_domain::native_weapon_grade_metadata::{
    OriginalWeaponGradeMetadata, original_weapon_grade_catalog, original_weapon_grade_metadata,
};

#[test]
fn complete_closed_source_matches_fixed_numeric_fingerprint() {
    let rows: Vec<_> = original_weapon_grade_catalog().collect();
    assert_eq!(rows.len(), 797);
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
    assert_eq!(hash, 0xbf909eb70dda6545);
    let mut rarity_counts = [0; 6];
    for row in rows {
        rarity_counts[row.rarity as usize] += 1;
        assert_eq!(original_weapon_grade_metadata(row.template), Some(row));
    }
    assert_eq!(rarity_counts, [121, 154, 264, 163, 80, 15]);
}

#[test]
fn nearby_weapon_levels_and_rarities_are_not_inferred() {
    for (template, rarity, level, third_raw) in [
        (27000, 0, 1, 45),
        (27155, 3, 65, 45),
        (27500, 3, 15, 45),
        (27800, 0, 5, 45),
        (28200, 0, 20, 48),
        (28311, 5, 0, 48),
        (28334, 3, 65, 48),
    ] {
        assert_eq!(
            original_weapon_grade_metadata(template),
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
fn original_quest_weapon_nine_templates_keep_independent_grades() {
    for (template, rarity, level, third_raw) in [
        (102030225, 2, 25, 48),
        (402030091, 1, 5, 48),
        (102030227, 2, 35, 48),
        (106040148, 2, 25, 45),
        (106040494, 1, 5, 45),
        (106040150, 2, 35, 45),
        (109040035, 2, 25, 45),
        (409040106, 1, 5, 45),
        (109040037, 2, 35, 45),
    ] {
        assert_eq!(
            original_weapon_grade_metadata(template),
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
fn gaps_and_other_catalogues_do_not_supply_default_metadata() {
    for template in [0, 26999, 27156, 27501, 27756, 28335, 102030226, u32::MAX] {
        assert_eq!(original_weapon_grade_metadata(template), None);
    }
}
