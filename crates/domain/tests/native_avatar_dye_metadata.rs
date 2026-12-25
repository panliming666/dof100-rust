use dof100_domain::native_avatar_dye_metadata::{
    AVATAR_DYE_SOURCE_FIRST, AVATAR_DYE_SOURCE_LAST, AvatarDyeSourceFamily,
    avatar_dye_source_metadata,
};
use std::collections::BTreeSet;

#[test]
fn all_original_material_colors_and_grade_family_boundaries() {
    // Independent original source rows in item ID order, including repeated
    // colors across the ordinary and rare material families.
    let expected = [
        0, 24, 16, 10, 23, 25, 2, 9, 21, 1, 26, 33, 17, 3,
        11, 32, 12, 18, 4, 5, 28, 29, 13, 31, 35, 19, 20, 27,
        6, 15, 14, 7, 34, 30, 22, 8, 36, 37, 38, 39, 40, 41,
        42, 43, 44, 45, 46, 47, 8, 34, 32, 20, 28, 35, 17, 26,
        16, 24, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    ];
    assert_eq!(AVATAR_DYE_SOURCE_FIRST, 490704668);
    assert_eq!(AVATAR_DYE_SOURCE_LAST, 490704737);
    let mut all_colors = BTreeSet::new();
    for (item, original_color) in (490704668..=490704737).zip(expected) {
        let row = avatar_dye_source_metadata(item).unwrap();
        assert_eq!(row.material, item);
        assert_eq!(row.color, original_color);
        let family = match item {
            490704668 => AvatarDyeSourceFamily::Reset,
            490704669..=490704715 => AvatarDyeSourceFamily::Ordinary,
            _ => AvatarDyeSourceFamily::Rare,
        };
        assert_eq!(row.family, family);
        all_colors.insert(row.color);
    }
    assert_eq!(all_colors, (0..=47).collect::<BTreeSet<u8>>());
}

#[test]
fn repeated_display_color_keeps_original_distinct_material_family() {
    let ordinary = avatar_dye_source_metadata(490704703).unwrap();
    let rare = avatar_dye_source_metadata(490704716).unwrap();
    assert_eq!((ordinary.color, rare.color), (8, 8));
    assert_eq!(ordinary.family, AvatarDyeSourceFamily::Ordinary);
    assert_eq!(rare.family, AvatarDyeSourceFamily::Rare);
    assert_ne!(ordinary.material, rare.material);
}

#[test]
fn unknown_materials_do_not_get_reset_or_neighboring_colors() {
    for material in [0, 490704667, 490704738, u32::MAX] {
        assert!(avatar_dye_source_metadata(material).is_none());
    }
}
