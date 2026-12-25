use dof100_domain::{
    native_weapon_grade_100_101::original_weapon_grade_100_101_catalog,
    native_weapon_grade_102::original_weapon_grade_102_catalog,
    native_weapon_grade_104::original_weapon_grade_104_catalog,
    native_weapon_grade_106::original_weapon_grade_106_catalog,
    native_weapon_grade_108::original_weapon_grade_108_catalog,
    native_weapon_grade_109::original_weapon_grade_109_catalog,
    native_weapon_grade_114_116::original_weapon_grade_114_116_catalog,
    native_weapon_grade_400_416::original_weapon_grade_400_416_catalog,
    native_weapon_grade_400_416::original_weapon_grade_400_416_metadata,
    native_weapon_grade_legacy::original_legacy_weapon_grade_catalog,
    native_weapon_grade_metadata::original_weapon_grade_catalog,
    native_weapon_grade_metadata::{OriginalWeaponGradeMetadata, original_weapon_grade_metadata},
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_catalog,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_catalog,
};

fn numeric_fingerprint(rows: &[OriginalWeaponGradeMetadata]) -> u64 {
    rows.iter()
        .flat_map(|r| [r.template, r.rarity, r.level, r.third_raw])
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn original_400_416_closed_table_matches_source_fingerprint() {
    let rows: Vec<_> = original_weapon_grade_400_416_catalog().collect();
    assert_eq!(rows.len(), 2966);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    assert_eq!(numeric_fingerprint(&rows), 0xb23a36ffcfe32c60);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
        assert_eq!(
            original_weapon_grade_400_416_metadata(row.template),
            Some(row)
        );
        assert_eq!(original_weapon_grade_metadata(row.template), None);
    }
    assert_eq!(counts, [202, 125, 81, 1245, 604, 24, 685]);
}

#[test]
fn entire_weapon_rules_source_scope_is_complete_and_disjoint() {
    let mut rows = Vec::new();
    rows.extend(original_weapon_grade_catalog());
    rows.extend(original_legacy_weapon_grade_catalog());
    rows.extend(original_mid_id_weapon_grade_catalog());
    rows.extend(original_seven_digit_weapon_grade_catalog());
    rows.extend(original_weapon_grade_100_101_catalog());
    rows.extend(original_weapon_grade_102_catalog());
    rows.extend(original_weapon_grade_104_catalog());
    rows.extend(original_weapon_grade_106_catalog());
    rows.extend(original_weapon_grade_108_catalog());
    rows.extend(original_weapon_grade_109_catalog());
    rows.extend(original_weapon_grade_114_116_catalog());
    rows.extend(original_weapon_grade_400_416_catalog());
    rows.sort_unstable_by_key(|row| row.template);
    assert_eq!(rows.len(), 28499);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    assert_eq!(numeric_fingerprint(&rows), 0x0edfa884882f0eb0);
    let mut counts = [0; 7];
    for row in rows {
        counts[row.rarity as usize] += 1;
    }
    assert_eq!(counts, [1679, 1202, 4711, 11214, 2853, 3828, 3012]);
}

#[test]
fn original_raw_fields_preserve_grade_six_and_zero_values() {
    for (template, rarity, level, third_raw) in [
        (400990031, 3, 20, 35),
        (401000000, 6, 74, 45),
        (402000000, 6, 76, 48),
        (409040109, 1, 10, 45),
        (410400001, 3, 1, 40),
        (416030062, 4, 100, 45),
        (401000000, 6, 74, 45),
        (401000001, 6, 78, 45),
        (408000000, 3, 0, 35),
        (408000001, 3, 0, 35),
    ] {
        assert_eq!(
            original_weapon_grade_400_416_metadata(template),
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
fn original_gaps_and_previous_quest_rows_return_none() {
    for template in [
        0,
        27800,
        116601516,
        400990030,
        400990037,
        402030091,
        409040106,
        416030063,
        u32::MAX,
    ] {
        assert_eq!(original_weapon_grade_400_416_metadata(template), None);
    }
    assert_eq!(
        original_weapon_grade_metadata(402030091).map(|r| (r.rarity, r.level, r.third_raw)),
        Some((1, 5, 48))
    );
    assert_eq!(
        original_weapon_grade_metadata(409040106).map(|r| (r.rarity, r.level, r.third_raw)),
        Some((1, 5, 45))
    );
}
