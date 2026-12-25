//! Fixed source catalog cross-check, not an item classification rule.
//! C# a29b631: WeaponRules.Pvf.cs 88fa5959 (3849 ranges),
//! wear-sale.json.gz 92734eb0, equipment-meta.json.gz 232d3b00,
//! medal-daphne.json f05a2150 (Flags only). The three observed sets
//! are disjoint in these exact source snapshots, not by ID convention.

use dof100_domain::{
    native_high_nonweapon_metadata as high, native_level100_nonweapon_metadata as level100,
    native_low_nonweapon_metadata as low, native_medal_metadata as medal,
    native_stage_nonweapon_metadata as stage,
    native_weapon_grade_100_101::original_weapon_grade_100_101_catalog,
    native_weapon_grade_102::original_weapon_grade_102_catalog,
    native_weapon_grade_104::original_weapon_grade_104_catalog,
    native_weapon_grade_106::original_weapon_grade_106_catalog,
    native_weapon_grade_108::original_weapon_grade_108_catalog,
    native_weapon_grade_109::original_weapon_grade_109_catalog,
    native_weapon_grade_114_116::original_weapon_grade_114_116_catalog,
    native_weapon_grade_400_416::original_weapon_grade_400_416_catalog,
    native_weapon_grade_legacy::original_legacy_weapon_grade_catalog,
    native_weapon_grade_metadata::original_weapon_grade_catalog,
    native_weapon_grade_mid_id::original_mid_id_weapon_grade_catalog,
    native_weapon_grade_seven_digit::original_seven_digit_weapon_grade_catalog,
};
use std::collections::BTreeMap;

#[test]
fn original_three_source_catalogs_have_exact_observed_id_intersection() {
    let weapons = original_weapon_grade_catalog()
        .chain(original_legacy_weapon_grade_catalog())
        .chain(original_mid_id_weapon_grade_catalog())
        .chain(original_seven_digit_weapon_grade_catalog())
        .chain(original_weapon_grade_100_101_catalog())
        .chain(original_weapon_grade_102_catalog())
        .chain(original_weapon_grade_104_catalog())
        .chain(original_weapon_grade_106_catalog())
        .chain(original_weapon_grade_108_catalog())
        .chain(original_weapon_grade_109_catalog())
        .chain(original_weapon_grade_114_116_catalog())
        .chain(original_weapon_grade_400_416_catalog());
    let mut ids = BTreeMap::<u32, u8>::new();
    for row in weapons {
        assert_eq!(ids.insert(row.template, 1), None, "weapon {}", row.template);
    }
    assert_eq!(ids.len(), 28_499);

    for level in 0u8..=100 {
        let rows: Vec<u32> = match level {
            0..=69 => low::entries(level)
                .unwrap()
                .map(|r| r.item_template)
                .collect(),
            85 | 86 | 90 | 95 => stage::entries(level)
                .unwrap()
                .map(|r| r.item_template)
                .collect(),
            70..=97 => high::entries(level)
                .unwrap()
                .map(|r| r.item_template)
                .collect(),
            100 => level100::entries().map(|r| r.item_template).collect(),
            // Both source intersections are empty at these exact levels.
            98 | 99 => Vec::new(),
            _ => unreachable!(),
        };
        for id in rows {
            assert_eq!(ids.insert(id, 2), None, "nonweapon {id}");
        }
    }
    assert_eq!(ids.len(), 28_499 + 50_890);
    for row in medal::entries() {
        assert_eq!(
            ids.insert(row.item_template, 3),
            None,
            "medal {}",
            row.item_template
        );
    }
    assert_eq!(ids.len(), 79_437);

    let mut counts = [0usize; 3];
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for (id, tag) in ids {
        counts[usize::from(tag - 1)] += 1;
        for byte in id.to_le_bytes().into_iter().chain([tag]) {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    assert_eq!(counts, [28_499, 50_890, 48]);
    assert_eq!(digest, 0xc9be_13ce_818e_1c62);
}
