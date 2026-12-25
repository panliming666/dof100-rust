use dof100_domain::native_medal_metadata::{MedalMetadata, SOURCE_ROW_COUNT, entries, metadata};

#[test]
fn exact_full_source_flag_level_rarity_and_numeric_digest() {
    assert_eq!(SOURCE_ROW_COUNT, 48);
    assert_eq!(entries().len(), SOURCE_ROW_COUNT);
    let mut rarity = [0usize; 8];
    let mut count50 = 0;
    let mut count17 = 0;
    let mut count_true = 0;
    let mut last = 0u32;
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for row in entries() {
        assert!(row.item_template > last);
        assert_eq!(metadata(row.item_template), Some(row));
        count50 += usize::from(row.raw_level == 50);
        count17 += usize::from(row.raw_level == 17);
        count_true += usize::from(row.raw_flag);
        rarity[usize::from(row.raw_rarity)] += 1;
        for b in row.item_template.to_le_bytes().into_iter().chain([
            u8::from(row.raw_flag),
            row.raw_level,
            row.raw_rarity,
        ]) {
            digest ^= u64::from(b);
            digest = digest.wrapping_mul(0x100_0000_01b3);
        }
        last = row.item_template;
    }
    assert_eq!((count50, count17, count_true), (47, 1, 1));
    assert_eq!(rarity, [6, 6, 8, 14, 0, 0, 14, 0]);
    assert_eq!(digest, 0x8ad9_104e_c102_e851);
}

#[test]
fn representative_raw_source_values_and_nonmember_rejection() {
    for (item_template, raw_flag, raw_level, raw_rarity) in [
        (100380017, false, 50, 0),
        (100380018, false, 50, 1),
        (100380019, false, 50, 2),
        (100380020, false, 50, 3),
        (100380051, false, 50, 6),
        (100380063, false, 50, 6),
        (500380000, true, 17, 6),
    ] {
        assert_eq!(
            metadata(item_template),
            Some(MedalMetadata {
                item_template,
                raw_flag,
                raw_level,
                raw_rarity
            })
        );
    }
    for unknown in [0, 89999, 90000, 100380016, 100380064, 500380001, u32::MAX] {
        assert_eq!(metadata(unknown), None);
    }
}
