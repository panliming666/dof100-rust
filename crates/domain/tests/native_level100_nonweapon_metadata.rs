use dof100_domain::native_level100_nonweapon_metadata::{
    Level100EquipmentMetadata, SOURCE_LEVEL, SOURCE_ROW_COUNT, entries, metadata,
};

#[test]
fn exact_original_source_rows_counts_order_and_numeric_digest() {
    assert_eq!(SOURCE_LEVEL, 100);
    assert_eq!(SOURCE_ROW_COUNT, 3023);
    assert_eq!(entries().len(), SOURCE_ROW_COUNT);
    let mut slots = [0usize; 26];
    let mut rarities = [0usize; 8];
    let mut last = 0u32;
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for row in entries() {
        assert!(row.item_template > last && row.item_template <= i32::MAX as u32);
        assert_eq!(row.source_level, 100);
        assert!(matches!(row.source_slot, 12..=16 | 18..=23));
        slots[usize::from(row.source_slot)] += 1;
        rarities[usize::from(row.raw_rarity)] += 1;
        assert_eq!(metadata(row.item_template), Some(row));
        last = row.item_template;
        // Numeric FNV-1a fixture: little-endian item ID, slot, rarity only.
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
    assert_eq!(
        slots,
        [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 449, 599, 439, 499, 499, 0, 96, 89, 89, 91, 92, 81,
            0, 0
        ]
    );
    assert_eq!(rarities, [42, 42, 42, 104, 1994, 0, 688, 111]);
    assert_eq!(digest, 0xc9a8_3707_7ddc_151c);
    assert_eq!(last, 400390369);
}

#[test]
fn source_examples_for_every_slot_and_rarity_unknown_stays_unknown() {
    for (id, slot, rarity) in [
        (100150752, 12, 0),
        (100050881, 13, 0),
        (100200726, 14, 0),
        (100100782, 15, 0),
        (100250744, 16, 0),
        (100345233, 18, 0),
        (100353394, 19, 0),
        (100390321, 20, 0),
        (100301117, 21, 0),
        (100312827, 22, 0),
        (100322706, 23, 0),
        (100050883, 13, 1),
        (100050884, 13, 2),
        (100050885, 13, 3),
        (100050882, 13, 4),
        (100050887, 13, 6),
        (100050897, 13, 7),
        (400390369, 20, 4),
    ] {
        assert_eq!(
            metadata(id),
            Some(Level100EquipmentMetadata {
                item_template: id,
                source_level: 100,
                source_slot: slot,
                raw_rarity: rarity,
            })
        );
    }
    for unknown_or_out_of_scope in [0, 100050880, 101010912, 400180181, 400390370, u32::MAX] {
        assert_eq!(metadata(unknown_or_out_of_scope), None);
    }
}
