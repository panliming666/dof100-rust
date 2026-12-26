use dof100_content_reference::{
    REFERENCE_SOURCE_VERSION,
    title_book_page_cells::{title_book_page_cell, title_book_page_cells},
};
use std::collections::BTreeSet;

#[test]
fn fixed_reference_matches_complete_numeric_source() {
    let rows = title_book_page_cells();
    assert_eq!(REFERENCE_SOURCE_VERSION, "100CN 1.2");
    assert_eq!(rows.len(), 263);
    let mut keys = BTreeSet::new();
    let mut titles = BTreeSet::new();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;

    for row in rows {
        assert!(keys.insert((row.tab, row.cell)));
        assert!(titles.insert(row.title_id));
        assert_eq!(title_book_page_cell(row.tab, row.cell), Some(row.title_id));
        for field in [row.tab, row.cell, row.title_id] {
            for byte in field.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }

    assert_eq!(keys.len(), 263);
    assert_eq!(titles.len(), 263);
    assert_eq!(hash, 0x8b12_e802_d9bb_e5b9);
    for pair in rows.windows(2) {
        let first = (pair[0].tab, pair[0].cell);
        let second = (pair[1].tab, pair[1].cell);
        assert!(first < second);
    }
}

#[test]
fn fixed_tab_distributions_and_boundaries_match_source() {
    let rows = title_book_page_cells();
    for (tab, count, last_cell, min_id, max_id) in [
        (0, 104, 175, 26596, 400330134),
        (1, 86, 185, 26648, 400330344),
        (2, 24, 46, 100331198, 100331221),
        (3, 49, 93, 26541, 26589),
    ] {
        let page: Vec<_> = rows.iter().filter(|row| row.tab == tab).collect();
        assert_eq!(page.len(), count);
        assert_eq!(page.first().unwrap().cell, 0);
        assert_eq!(page.last().unwrap().cell, last_cell);
        assert_eq!(page.iter().map(|row| row.title_id).min(), Some(min_id));
        assert_eq!(page.iter().map(|row| row.title_id).max(), Some(max_id));
        assert_eq!(title_book_page_cell(tab, last_cell + 1), None);
    }
}

#[test]
fn representative_cells_keep_the_original_nonmonotone_title_ids() {
    for (tab, cell, id) in [
        (0, 0, 26596),
        (0, 31, 100331284),
        (0, 175, 400330134),
        (1, 120, 100331608),
        (1, 121, 100331607),
        (1, 178, 400330344),
        (1, 179, 400330335),
        (1, 185, 100332216),
        (2, 46, 100331221),
        (3, 0, 26541),
        (3, 93, 26589),
    ] {
        assert_eq!(title_book_page_cell(tab, cell), Some(id));
    }
}

#[test]
fn holes_and_unrepresented_tabs_have_no_fixed_source_row() {
    for (tab, cell) in [
        (0, 6),
        (0, 9),
        (1, 8),
        (1, 39),
        (2, 6),
        (3, 5),
        (3, 94),
        (4, 0),
        (4, 9),
        (4, 10),
        (4, 99),
        (4, 100),
        (5, 0),
        (u32::MAX, 0),
        (0, u32::MAX),
    ] {
        assert_eq!(title_book_page_cell(tab, cell), None);
    }
}
