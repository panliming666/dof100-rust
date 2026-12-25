use dof100_domain::native_low_nonweapon_metadata::{
    LowEquipmentMetadata, SOURCE_ROW_COUNT, entries, metadata, source_count,
};
use std::collections::BTreeSet;

const SOURCE_LEVEL_FIXTURES: [(usize, u64); 70] = [
    (5491, 0x8c9a_0478_ff06_f322), // raw level 0
    (3312, 0x13bc_0658_b8eb_97d0), // raw level 1
    (3, 0xb3ed_1c23_013b_235b),    // raw level 2
    (44, 0x4a8a_8366_e3c5_0a70),   // raw level 3
    (5, 0x643b_6b08_8076_7dc1),    // raw level 4
    (109, 0x3385_01d2_f162_94c2),  // raw level 5
    (27, 0xa4d7_4a8c_0a0d_7a14),   // raw level 6
    (27, 0x7ee6_6b86_fe8e_a468),   // raw level 7
    (40, 0x0252_2668_a32d_3a93),   // raw level 8
    (1, 0x425d_5609_c9f4_40f9),    // raw level 9
    (211, 0x1fe9_1b3c_3644_05b4),  // raw level 10
    (61, 0x21f3_5962_9c83_4f1f),   // raw level 11
    (9, 0xbdf7_521d_f9d9_4c3d),    // raw level 12
    (23, 0x55bb_1ace_0b13_a5a9),   // raw level 13
    (35, 0x5735_d5ed_07eb_764b),   // raw level 14
    (249, 0x649c_ea59_19e2_9e45),  // raw level 15
    (28, 0xffc3_d39f_871d_5993),   // raw level 16
    (52, 0x612b_2cb4_d5fc_8e3a),   // raw level 17
    (26, 0xe248_1545_f2b8_a98b),   // raw level 18
    (25, 0xc40d_2593_3afa_196c),   // raw level 19
    (423, 0xaa71_5db2_d836_c43f),  // raw level 20
    (21, 0x0a6c_7132_93c2_6a20),   // raw level 21
    (27, 0x76bd_9055_6e64_fc83),   // raw level 22
    (52, 0x82c3_d9ec_a345_26f6),   // raw level 23
    (24, 0xb693_0909_a896_fcf1),   // raw level 24
    (385, 0xd410_e0d8_6c46_4d22),  // raw level 25
    (51, 0x5275_1206_d42e_1b12),   // raw level 26
    (30, 0x2d38_e647_44b9_2e3e),   // raw level 27
    (26, 0xb950_e520_6ff1_ee32),   // raw level 28
    (55, 0x9fb6_24dc_3a55_40f3),   // raw level 29
    (467, 0x0072_348c_9890_7121),  // raw level 30
    (23, 0x994c_94d2_1a4d_1e98),   // raw level 31
    (56, 0x9d44_fea4_2ce4_5cab),   // raw level 32
    (28, 0x5f14_1eee_a0cc_4c53),   // raw level 33
    (27, 0xcb14_da8d_06de_3bf8),   // raw level 34
    (606, 0x1afc_e4f7_3137_e3b7),  // raw level 35
    (21, 0xb0d3_6171_175b_30de),   // raw level 36
    (38, 0x71c9_8a08_0335_e4a9),   // raw level 37
    (51, 0x0e53_bcce_7fb2_c210),   // raw level 38
    (39, 0x0e63_f8c0_8ce1_eab3),   // raw level 39
    (836, 0x6e85_b0b5_a38b_fa0c),  // raw level 40
    (42, 0xf140_6132_035c_608f),   // raw level 41
    (14, 0xe6b6_18a2_c291_a2dd),   // raw level 42
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 43
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 44
    (563, 0x27e3_9d94_bcc0_acc2),  // raw level 45
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 46
    (10, 0xb154_a1f5_86b3_fda7),   // raw level 47
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 48
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 49
    (2780, 0x2a2d_d8c9_1f14_6d10), // raw level 50
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 51
    (1, 0xf9b2_7e61_9adc_e828),    // raw level 52
    (1, 0x0ce1_7ea9_3eea_a25f),    // raw level 53
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 54
    (649, 0xdcfb_3b04_ec76_7ff2),  // raw level 55
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 56
    (76, 0xaa3b_3dda_ccf3_cde1),   // raw level 57
    (12, 0xc5b5_f9a3_ce68_f81b),   // raw level 58
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 59
    (1176, 0x2d4b_8b43_3e46_7d0d), // raw level 60
    (7, 0x7d3e_16fd_a2d6_0f1e),    // raw level 61
    (113, 0x028a_6d62_ff52_2485),  // raw level 62
    (6, 0x6336_bdeb_0424_4eea),    // raw level 63
    (28, 0x7a08_e620_30cd_b2cd),   // raw level 64
    (1033, 0x2cc0_f48e_fbed_6b15), // raw level 65
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 66
    (47, 0xdcd7_adf3_6916_0846),   // raw level 67
    (17, 0x783b_767a_a0c9_2c5a),   // raw level 68
    (0, 0xcbf2_9ce4_8422_2325),    // raw level 69
];

#[test]
fn every_original_level_and_row_matches_source_count_lookup_and_digest() {
    assert_eq!(SOURCE_ROW_COUNT, 19_639);
    let mut all_ids = BTreeSet::new();
    let mut slots = [0usize; 26];
    let mut rarities = [0usize; 8];
    let mut full_digest = 0xcbf2_9ce4_8422_2325u64;
    for level in 0u8..=69 {
        let (expected_count, expected_digest) = SOURCE_LEVEL_FIXTURES[usize::from(level)];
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
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2505, 2949, 2490, 2773, 2701, 0, 919, 507, 38,
            1429, 1915, 1413, 0, 0
        ]
    );
    assert_eq!(rarities, [868, 1077, 4057, 3709, 1986, 7278, 664, 0]);
    assert_eq!(full_digest, 0xd3d2_720f_b473_39f3);
}

#[test]
fn raw_zero_is_a_source_value_and_unknown_levels_do_not_fallback() {
    for (source_level, item_template, source_slot, raw_rarity) in [
        (0, 10193, 13, 5),
        (1, 10000, 13, 0),
        (10, 10007, 13, 1),
        (20, 10018, 13, 0),
        (35, 10041, 13, 0),
        (50, 10080, 13, 0),
        (68, 20168, 21, 3),
        (68, 450104, 19, 3),
    ] {
        assert_eq!(
            metadata(source_level, item_template),
            Some(LowEquipmentMetadata {
                source_level,
                item_template,
                source_slot,
                raw_rarity,
            })
        );
        for wrong_level in [0, 1, 35, 50, 69, 70, 100] {
            if wrong_level != source_level {
                assert_eq!(metadata(wrong_level, item_template), None);
            }
        }
    }
    for empty in [43, 44, 46, 48, 49, 51, 54, 56, 59, 66, 69] {
        assert_eq!(source_count(empty), Some(0));
        assert_eq!(entries(empty).unwrap().count(), 0);
        assert_eq!(metadata(empty, 10193), None);
    }
    for unsupported in [70, 85, 86, 90, 95, 100, 255] {
        assert_eq!(source_count(unsupported), None);
        assert!(entries(unsupported).is_none());
    }
    for unknown in [0, 101010912, u32::MAX] {
        for level in [0, 1, 35, 50, 69] {
            assert_eq!(metadata(level, unknown), None);
        }
    }
}
