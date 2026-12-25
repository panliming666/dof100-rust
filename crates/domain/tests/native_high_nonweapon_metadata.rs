use dof100_domain::{
    native_high_nonweapon_metadata::{
        HighEquipmentMetadata, SOURCE_ROW_COUNT, entries, metadata, source_count,
    },
    native_level100_nonweapon_metadata as level100, native_low_nonweapon_metadata as low,
    native_stage_nonweapon_metadata as stage,
};
use std::collections::BTreeSet;

const SOURCE_LEVEL_FIXTURES: [(u8, usize, u64); 25] = [
    (70, 14559, 0xa94a_538b_b0b0_38f8),
    (71, 42, 0xea25_c7aa_6b8d_9199),
    (72, 48, 0x3997_5bec_11f8_9fa0),
    (73, 0, 0xcbf2_9ce4_8422_2325),
    (74, 11, 0x5aae_a384_d060_36c6),
    (75, 634, 0x845c_66b7_be59_306e),
    (76, 26, 0xe33c_953e_6ceb_e8b1),
    (77, 2, 0x53e3_0700_f94c_60ce),
    (78, 84, 0xd166_3254_871a_8be9),
    (79, 0, 0xcbf2_9ce4_8422_2325),
    (80, 1339, 0x1723_fea6_cb87_ac3d),
    (81, 0, 0xcbf2_9ce4_8422_2325),
    (82, 44, 0xd535_f77e_e850_a268),
    (83, 0, 0xcbf2_9ce4_8422_2325),
    (84, 0, 0xcbf2_9ce4_8422_2325),
    (86, 0, 0xcbf2_9ce4_8422_2325),
    (87, 0, 0xcbf2_9ce4_8422_2325),
    (88, 0, 0xcbf2_9ce4_8422_2325),
    (89, 0, 0xcbf2_9ce4_8422_2325),
    (91, 0, 0xcbf2_9ce4_8422_2325),
    (92, 0, 0xcbf2_9ce4_8422_2325),
    (93, 0, 0xcbf2_9ce4_8422_2325),
    (94, 0, 0xcbf2_9ce4_8422_2325),
    (96, 0, 0xcbf2_9ce4_8422_2325),
    (97, 128, 0xe56d_3e73_729e_a468),
];

#[test]
fn each_high_source_level_row_and_digest_are_exact() {
    assert_eq!(SOURCE_ROW_COUNT, 16_917);
    let mut all_ids = BTreeSet::new();
    let mut slots = [0usize; 26];
    let mut rarities = [0usize; 8];
    let mut full_digest = 0xcbf2_9ce4_8422_2325u64;
    for (level, expected_count, expected_digest) in SOURCE_LEVEL_FIXTURES {
        assert_eq!(source_count(level), Some(expected_count));
        let mut count = 0;
        let mut last = 0u32;
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        for row in entries(level).unwrap() {
            assert!(row.item_template > last && row.item_template <= i32::MAX as u32);
            assert!(all_ids.insert(row.item_template));
            assert_eq!(row.source_level, level);
            assert!(matches!(row.source_slot, 12..=16 | 18..=23));
            slots[usize::from(row.source_slot)] += 1;
            rarities[usize::from(row.raw_rarity)] += 1;
            assert_eq!(metadata(level, row.item_template), Some(row));
            last = row.item_template;
            count += 1;
            full_digest ^= u64::from(level);
            full_digest = full_digest.wrapping_mul(0x100_0000_01b3);
            for byte in row
                .item_template
                .to_le_bytes()
                .into_iter()
                .chain([row.source_slot, row.raw_rarity])
            {
                digest ^= u64::from(byte);
                digest = digest.wrapping_mul(0x100_0000_01b3);
                full_digest ^= u64::from(byte);
                full_digest = full_digest.wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(count, expected_count);
        assert_eq!(digest, expected_digest);
    }
    assert_eq!(all_ids.len(), SOURCE_ROW_COUNT);
    assert_eq!(
        slots,
        [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1853, 1899, 1847, 1887, 1851, 0, 1614, 1056, 2,
            1596, 1589, 1723, 0, 0
        ]
    );
    assert_eq!(rarities, [90, 90, 641, 1840, 563, 13332, 361, 0]);
    assert_eq!(full_digest, 0x43cd_2574_c06f_4740);
}

#[test]
fn exact_examples_empty_and_out_of_scope_levels() {
    for (source_level, item_template, source_slot, raw_rarity) in [
        (70, 10206, 13, 0),
        (71, 10190, 13, 3),
        (72, 100050207, 13, 6),
        (74, 100050278, 13, 3),
        (75, 2747567, 19, 3),
        (76, 100070228, 13, 3),
        (77, 440415, 18, 3),
        (78, 100050208, 13, 6),
        (80, 100050020, 13, 0),
        (82, 100060133, 13, 6),
        (97, 400050181, 13, 6),
    ] {
        assert_eq!(
            metadata(source_level, item_template),
            Some(HighEquipmentMetadata {
                source_level,
                item_template,
                source_slot,
                raw_rarity,
            })
        );
        for wrong_level in [0, 70, 75, 80, 85, 86, 90, 95, 97, 100] {
            if wrong_level != source_level {
                assert_eq!(metadata(wrong_level, item_template), None);
            }
        }
    }
    for empty in [73, 79, 81, 83, 84, 86, 87, 88, 89, 91, 92, 93, 94, 96] {
        assert_eq!(source_count(empty), Some(0));
        assert_eq!(entries(empty).unwrap().count(), 0);
    }
    for unsupported in [0, 69, 85, 90, 95, 98, 99, 100, 255] {
        assert_eq!(source_count(unsupported), None);
        assert!(entries(unsupported).is_none());
    }
    for unknown in [0, 101010912, u32::MAX] {
        for level in [70, 80, 97] {
            assert_eq!(metadata(level, unknown), None);
        }
    }
}

#[test]
fn four_independent_catalogs_match_complete_original_numeric_intersection() {
    let mut all_ids = BTreeSet::new();
    let mut slots = [0usize; 26];
    let mut rarities = [0usize; 8];
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    assert_eq!(
        low::SOURCE_ROW_COUNT
            + stage::SOURCE_ROW_COUNT
            + SOURCE_ROW_COUNT
            + level100::SOURCE_ROW_COUNT,
        50_890
    );
    for level in 0u8..=100 {
        let rows: Vec<_> = match level {
            0..=69 => low::entries(level)
                .unwrap()
                .map(|r| (r.source_level, r.item_template, r.source_slot, r.raw_rarity))
                .collect(),
            85 | 86 | 90 | 95 => stage::entries(level)
                .unwrap()
                .map(|r| (r.source_level, r.item_template, r.source_slot, r.raw_rarity))
                .collect(),
            70..=97 => entries(level)
                .unwrap()
                .map(|r| (r.source_level, r.item_template, r.source_slot, r.raw_rarity))
                .collect(),
            100 => level100::entries()
                .map(|r| (r.source_level, r.item_template, r.source_slot, r.raw_rarity))
                .collect(),
            // Explicit original-source scan found no intersection rows at either level.
            98 | 99 => Vec::new(),
            _ => unreachable!(),
        };
        let mut last = 0;
        for (raw_level, id, slot, rarity) in rows {
            assert_eq!(raw_level, level);
            assert!(id > last);
            assert!(all_ids.insert(id));
            slots[usize::from(slot)] += 1;
            rarities[usize::from(rarity)] += 1;
            last = id;
            for byte in [level]
                .into_iter()
                .chain(id.to_le_bytes())
                .chain([slot, rarity])
            {
                digest ^= u64::from(byte);
                digest = digest.wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    assert_eq!(all_ids.len(), 50_890);
    assert_eq!(
        slots,
        [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6085, 6741, 6054, 6451, 6343, 0, 3616, 2583, 859,
            3849, 4338, 3971, 0, 0
        ]
    );
    assert_eq!(rarities, [1116, 1301, 4917, 6094, 6043, 20610, 10698, 111]);
    assert_eq!(digest, 0xa784_8f95_4c58_280a);
}
