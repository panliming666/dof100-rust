use dof100_domain::native_stage_nonweapon_metadata::{
    SOURCE_ROW_COUNT, StageEquipmentMetadata, entries, metadata, source_count,
};

#[test]
fn original_source_counts_digests_and_each_lookup_are_exact_by_level() {
    assert_eq!(SOURCE_ROW_COUNT, 11_311);
    let expected = [
        (
            85,
            3190,
            [
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 455, 471, 455, 469, 469, 0, 289, 186, 0, 127,
                121, 148, 0, 0,
            ],
            [30, 30, 59, 293, 386, 0, 2392, 0],
            0xad8c_9353_c242_2935u64,
        ),
        (
            90,
            1004,
            [
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 150, 150, 150, 150, 150, 0, 38, 48, 56, 37, 38,
                37, 0, 0,
            ],
            [31, 31, 31, 86, 209, 0, 616, 0],
            0x0970_c813_acc3_6b53u64,
        ),
        (
            95,
            7117,
            [
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 673, 673, 673, 673, 673, 0, 660, 697, 674, 569,
                583, 569, 0, 0,
            ],
            [55, 31, 87, 62, 905, 0, 5977, 0],
            0xb5c9_a2a3_861a_5cd5u64,
        ),
    ];
    let mut total = 0;
    for (level, expected_count, expected_slots, expected_rarities, expected_digest) in expected {
        assert_eq!(source_count(level), Some(expected_count));
        let mut count = 0;
        let mut slots = [0usize; 26];
        let mut rarities = [0usize; 8];
        let mut last = 0u32;
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        for row in entries(level).unwrap() {
            assert!(row.item_template > last && row.item_template <= i32::MAX as u32);
            assert_eq!(row.source_level, level);
            assert!(matches!(row.source_slot, 12..=16 | 18..=23));
            slots[usize::from(row.source_slot)] += 1;
            rarities[usize::from(row.raw_rarity)] += 1;
            assert_eq!(metadata(level, row.item_template), Some(row));
            last = row.item_template;
            count += 1;
            for byte in row
                .item_template
                .to_le_bytes()
                .into_iter()
                .chain([row.source_slot, row.raw_rarity])
            {
                digest ^= u64::from(byte);
                digest = digest.wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(count, expected_count);
        assert_eq!(slots, expected_slots);
        assert_eq!(rarities, expected_rarities);
        assert_eq!(digest, expected_digest);
        total += count;
    }
    assert_eq!(total, SOURCE_ROW_COUNT);
}

#[test]
fn exact_source_examples_cross_level_unknown_and_empty_86() {
    for (level, item_template, source_slot, raw_rarity) in [
        (85, 100050074, 13, 6),
        (85, 400350149, 19, 6),
        (90, 100050696, 13, 4),
        (90, 400390430, 20, 3),
        (95, 100050792, 13, 4),
        (95, 400390434, 20, 6),
    ] {
        let row = StageEquipmentMetadata {
            item_template,
            source_level: level,
            source_slot,
            raw_rarity,
        };
        assert_eq!(metadata(level, item_template), Some(row));
        for wrong_level in [85, 86, 90, 95, 100] {
            if wrong_level != level {
                assert_eq!(metadata(wrong_level, item_template), None);
            }
        }
    }
    assert_eq!(source_count(86), Some(0));
    assert_eq!(entries(86).unwrap().count(), 0);
    for level in [0, 1, 84, 87, 89, 91, 94, 96, 100, 255] {
        assert_eq!(source_count(level), None);
        assert!(entries(level).is_none());
    }
    for level in [85, 86, 90, 95] {
        for unknown in [0, 101010912, u32::MAX] {
            assert_eq!(metadata(level, unknown), None);
        }
    }
}
