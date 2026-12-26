use dof100_domain::native_worn_craft_display::original_forge_success_raw;

#[test]
fn original_eight_forge_success_fields_in_source_order() {
    // C# WeaponCraftCN.Success (blob 3c26516c) exact raw numeric table.
    // The original NativeForgeDurabilityRegression also confirms index 0.
    let expected = [10000, 5000, 5000, 3000, 3000, 1500, 1500, 750];
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6, 7].map(original_forge_success_raw),
        expected.map(Some)
    );
}

#[test]
fn unknown_rank_index_does_not_invent_a_success_field() {
    for rank_index in 8..=u8::MAX {
        assert_eq!(original_forge_success_raw(rank_index), None);
    }
}
