use dof100_domain::native_town_aeterna_source_metadata::{
    RawTownRectangle, raw_aeterna_required_source, raw_town_source_region, raw_town_source_regions,
};

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
}

#[test]
fn town_regions_preserve_all_original_ordered_fields() {
    let rows = raw_town_source_regions();
    assert_eq!(rows.len(), 82);
    assert_eq!(
        rows.iter().map(|row| row.rectangles.len()).sum::<usize>(),
        576
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.town)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        20
    );
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for row in rows {
        assert_eq!(raw_town_source_region(row.town, row.area), Some(row));
        for value in [
            row.town,
            row.area,
            row.level,
            row.quest,
            row.map.len() as u32,
        ] {
            hash_bytes(&mut hash, &value.to_le_bytes());
        }
        hash_bytes(&mut hash, row.map.as_bytes());
        hash_bytes(&mut hash, &(row.rectangles.len() as u32).to_le_bytes());
        for rect in row.rectangles {
            for value in [rect.x, rect.y, rect.width, rect.height] {
                hash_bytes(&mut hash, &value.to_le_bytes());
            }
        }
    }
    assert_eq!(hash, 0x5835_1dc3_31eb_bc6b);
}

#[test]
fn missing_keys_and_signed_coordinates_are_not_normalized() {
    let row = raw_town_source_region(92, 2).unwrap();
    assert_eq!(
        (row.level, row.quest, row.map),
        (100, 0, "chantri_storm.map")
    );
    assert_eq!(
        row.rectangles[7],
        RawTownRectangle {
            x: 37,
            y: -10,
            width: 320,
            height: 150
        }
    );
    assert_eq!(raw_town_source_region(6, 5).unwrap().level, 95);
    assert_eq!(raw_town_source_region(6, 4).unwrap().level, 71);
    assert!(raw_town_source_region(40, 6).is_none());
    assert!(raw_town_source_region(u32::MAX, u32::MAX).is_none());
}

#[test]
fn exact_independent_aeterna_source_array() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for index in 0..100 {
        hash_bytes(
            &mut hash,
            &raw_aeterna_required_source(index).unwrap().to_le_bytes(),
        );
    }
    assert_eq!(hash, 0xe580_4556_8d0f_75a2);
    assert_eq!(raw_aeterna_required_source(0), Some(0));
    assert_eq!(raw_aeterna_required_source(1), Some(0));
    assert_eq!(raw_aeterna_required_source(2), Some(3000));
    assert_eq!(raw_aeterna_required_source(99), Some(33_558_000));
    assert_eq!(raw_aeterna_required_source(100), None);
    assert_eq!(raw_aeterna_required_source(usize::MAX), None);
}
