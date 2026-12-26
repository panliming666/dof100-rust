use dof100_domain::native_sirocco_raid_route_metadata::{
    LAYOUTS, conquest_source_display_name, layout,
};

#[test]
fn original_conquest_names_preserve_exact_text_and_spacing() {
    // C# 246b876 sirocco-challenge-layouts.json, source blob 21d442b1.
    let expected = [
        (100000531, "法则之境"),
        (100000532, "知性之境"),
        (100000533, "苦难之境"),
        (100000534, "悬空之城"),
        (100000535, "真理的无欲之棺"),
        (100000536, "真理的意识之棺 : 莱斯特"),
        (100000537, "真理的意识之棺 : 拉维茜"),
        (100000538, "真理的意识之棺 : 吉里"),
        (100000539, "阴影之棺"),
    ];
    for (dungeon, original) in expected {
        assert_eq!(conquest_source_display_name(dungeon), Some(original));
        // Name metadata must not create a raid layout.
        assert!(layout(dungeon).is_none());
    }
}

#[test]
fn raid_layout_ids_and_unknown_values_are_not_conquest_names() {
    assert_eq!(LAYOUTS.len(), 123);
    for raid in &LAYOUTS {
        assert_eq!(conquest_source_display_name(raid.dungeon), None);
    }
    for unknown in [0, 100000530, 100000540, u32::MAX] {
        assert_eq!(conquest_source_display_name(unknown), None);
    }
}
