use dof100_domain::native_emblem_supplemental_colors::{
    EmblemSourceSocketColor::{self, A, B, C, D, S},
    supplemental_emblem_color_ranges, supplemental_emblem_source_colors,
};

fn fold(hash: &mut u64, byte: u8) {
    *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
}

fn source_letter(color: EmblemSourceSocketColor) -> u8 {
    match color {
        A => b'A',
        B => b'B',
        C => b'C',
        D => b'D',
        S => b'S',
    }
}

#[test]
fn all_original_supplement_rows_match_independent_source_fingerprint() {
    let ranges = supplemental_emblem_color_ranges();
    assert_eq!(ranges.len(), 262);
    let mut previous = 0;
    let mut count = 0;
    let mut hash = 0xcbf29ce484222325;
    for range in ranges {
        assert!(range.first > previous);
        assert!(range.last >= range.first);
        previous = range.last;
        for item in range.first..=range.last {
            count += 1;
            assert_eq!(supplemental_emblem_source_colors(item), Some(range.colors));
            for byte in item.to_le_bytes() {
                fold(&mut hash, byte);
            }
            fold(&mut hash, range.colors.len() as u8);
            for &color in range.colors {
                fold(&mut hash, source_letter(color));
            }
        }
    }
    assert_eq!(count, 1541);
    // Source list expanded and independently sorted by exact item ID.
    assert_eq!(hash, 0xf5aac576a364415f);
}

#[test]
fn source_preserves_multicolor_and_special_tags_without_slot_inference() {
    assert_eq!(supplemental_emblem_source_colors(10307852), Some(&[A][..]));
    assert_eq!(supplemental_emblem_source_colors(10303409), Some(&[B][..]));
    assert_eq!(supplemental_emblem_source_colors(10303410), Some(&[C][..]));
    assert_eq!(supplemental_emblem_source_colors(10307860), Some(&[D][..]));
    assert_eq!(supplemental_emblem_source_colors(10092545), Some(&[S][..]));
    assert_eq!(
        supplemental_emblem_source_colors(490706361),
        Some(&[A, B, C, D][..])
    );
    assert_eq!(
        supplemental_emblem_source_colors(10318997),
        Some(&[A, C][..])
    );
    assert_eq!(
        supplemental_emblem_source_colors(490007415),
        Some(&[B, D][..])
    );
    assert_eq!(S.source_tag(), "[S socket]");
}

#[test]
fn missing_supplement_never_fills_gaps_or_resolves_primary_catalogue() {
    for item in [0, 10092544, 10092551, 490710606, u32::MAX] {
        assert_eq!(supplemental_emblem_source_colors(item), None);
    }
}
