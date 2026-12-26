use dof100_content_reference::aeterna_equipment_book::{page_index, standard_index};

// Every source ID is inside one of these bounded, disjoint synthetic ranges.
// Enumerating the intervening IDs also tests the defaults between entries.
const SOURCE_RANGES: [(i32, i32); 42] = [
    (100051011, 100051027),
    (100060880, 100060896),
    (100070807, 100070823),
    (100080836, 100080852),
    (100090625, 100090641),
    (100100898, 100100914),
    (100110852, 100110868),
    (100120785, 100120801),
    (100130802, 100130818),
    (100140606, 100140622),
    (100150854, 100150870),
    (100160778, 100160794),
    (100170746, 100170762),
    (100180756, 100180772),
    (100190564, 100190580),
    (100200827, 100200843),
    (100210802, 100210818),
    (100220746, 100220762),
    (100230758, 100230774),
    (100240569, 100240585),
    (100250850, 100250866),
    (100260824, 100260840),
    (100270748, 100270764),
    (100280755, 100280771),
    (100290589, 100290605),
    (100301425, 100301441),
    (100313138, 100313154),
    (100323024, 100323040),
    (100345550, 100345566),
    (100353692, 100353708),
    (100390606, 100390622),
    (400060181, 400060191),
    (400110176, 400110186),
    (400160170, 400160180),
    (400210171, 400210181),
    (400260177, 400260187),
    (400300485, 400300498),
    (400310483, 400310496),
    (400320485, 400320498),
    (400340565, 400340586),
    (400350481, 400350502),
    (400390348, 400390369),
];

fn add_hash(hash: &mut u32, value: i32) {
    for byte in value.to_le_bytes() {
        *hash = (*hash ^ u32::from(byte)).wrapping_mul(0x01000193);
    }
}

#[test]
fn exact_reference_standard_and_page_fingerprints() {
    let mut standards = 0;
    let mut pages = [0; 3];
    let mut standard_hash = 0x811c9dc5u32;
    let mut page_hash = 0x811c9dc5u32;
    for (start, end) in SOURCE_RANGES {
        for id in start..=end {
            let standard = standard_index(id);
            if standard != id {
                standards += 1;
                add_hash(&mut standard_hash, id);
                add_hash(&mut standard_hash, standard);
                assert!((1..=3).contains(&page_index(standard)));
            }
            let page = page_index(id);
            if page != 0 {
                assert!((1..=3).contains(&page));
                pages[usize::try_from(page - 1).unwrap()] += 1;
                add_hash(&mut page_hash, id);
                add_hash(&mut page_hash, page);
            }
        }
    }
    assert_eq!(standards, 347);
    assert_eq!(pages, [110, 88, 88]);
    assert_eq!(standard_hash, 0xc703ad4a);
    assert_eq!(page_hash, 0xc5e4b414);
}

#[test]
fn distinct_source_variants_share_standard_indexes_without_implicit_page_conversion() {
    assert_eq!(standard_index(100051011), 100090625);
    assert_eq!(standard_index(100060880), 100090625);
    assert_eq!(standard_index(100090625), 100090625);
    assert_eq!(page_index(100090625), 2);
    assert_eq!(page_index(100051011), 0);
    assert_eq!(standard_index(100060890), 100051021);
    assert_eq!(page_index(100051021), 3);
    assert_eq!(standard_index(400390366), 400390355);
    assert_eq!(page_index(400390355), 1);
    assert_eq!(page_index(400060181), 1);
}

#[test]
fn entire_signed_input_domain_uses_original_defaults_when_unknown() {
    for id in [i32::MIN, -1, 0, 1, 100051010, 400390370, i32::MAX] {
        assert_eq!(standard_index(id), id);
        assert_eq!(page_index(id), 0);
    }
}
