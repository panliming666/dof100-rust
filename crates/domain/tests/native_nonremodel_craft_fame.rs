use dof100_domain::native_worn_craft_display::observed_nonremodel_craft_fame;

#[test]
fn original_ordinary_slot_weights_and_rank_rounding() {
    for (slot, rarity, rank, expected) in [
        (11, 6, 1, 5),
        (11, 7, 31, 165),
        (12, 3, 10, 16),
        (13, 3, 10, 16),
        (14, 3, 10, 16),
        (15, 3, 10, 16),
        (16, 3, 10, 16),
        (18, 4, 8, 20),
        (19, 4, 8, 20),
        (20, 4, 8, 20),
        (21, 2, 3, 7),
        (22, 2, 3, 7),
        (23, 2, 3, 7),
    ] {
        for upgrade_type in 0..=4 {
            assert_eq!(
                observed_nonremodel_craft_fame(slot, rarity, upgrade_type, rank, 0),
                Some(expected)
            );
        }
    }
}

#[test]
fn original_forge_fame_all_64_weapon_source_entries() {
    let expected = [
        [5, 5, 7, 8, 10, 5, 10, 11],
        [11, 11, 14, 17, 20, 11, 19, 21],
        [19, 19, 24, 29, 35, 19, 34, 37],
        [21, 21, 28, 33, 41, 21, 38, 43],
        [27, 27, 35, 42, 51, 27, 48, 53],
        [29, 29, 38, 46, 56, 29, 53, 59],
        [32, 32, 42, 50, 61, 32, 58, 64],
        [35, 35, 45, 54, 66, 35, 62, 69],
    ];
    for (index, row) in expected.into_iter().enumerate() {
        let forge = u8::try_from(index + 1).unwrap();
        for (index, expected) in row.into_iter().enumerate() {
            let rarity = u8::try_from(index).unwrap();
            assert_eq!(
                observed_nonremodel_craft_fame(11, rarity, 0, 0, forge),
                Some(expected)
            );
        }
    }
}

#[test]
fn weapon_contributions_take_max_and_other_slots_do_not_add_forge() {
    assert_eq!(observed_nonremodel_craft_fame(11, 6, 0, 1, 1), Some(10));
    assert_eq!(observed_nonremodel_craft_fame(11, 6, 4, 10, 8), Some(62));
    assert_eq!(observed_nonremodel_craft_fame(11, 6, 4, 31, 8), Some(149));
    assert_eq!(observed_nonremodel_craft_fame(12, 3, 1, 10, 8), Some(16));
    assert_eq!(observed_nonremodel_craft_fame(17, 7, 4, 31, 8), Some(0));
    for upgrade_type in [-1, 5, 128] {
        assert_eq!(
            observed_nonremodel_craft_fame(12, 6, upgrade_type, 31, 0),
            Some(0)
        );
        assert_eq!(
            observed_nonremodel_craft_fame(11, 6, upgrade_type, 31, 1),
            Some(10)
        );
    }
}

#[test]
fn explicit_zero_and_unsupported_input_boundaries() {
    assert_eq!(observed_nonremodel_craft_fame(11, 0, 0, 0, 0), Some(0));
    for (slot, rarity, rank, forge) in [
        (10, 0, 1, 0),
        (24, 0, 1, 0),
        (0, 0, 0, 0),
        (11, 8, 1, 0),
        (11, 0, 32, 0),
        (11, 0, 1, 9),
        (17, 8, 1, 0),
        (u8::MAX, 0, 1, 0),
    ] {
        assert_eq!(
            observed_nonremodel_craft_fame(slot, rarity, 0, rank, forge),
            None
        );
    }
}
