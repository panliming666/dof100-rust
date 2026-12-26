use dof100_content_reference::talisman_rune_fame::{rune_rarity_fame, talisman_rarity_fame};

#[test]
fn talisman_rarity_matches_original_single_contribution() {
    for (rarity, expected) in [(0, 40), (1, 60), (2, 80), (3, 120), (4, 185)] {
        assert_eq!(talisman_rarity_fame(rarity), Some(expected));
    }
    assert_eq!(talisman_rarity_fame(5), Some(185));
    assert_eq!(talisman_rarity_fame(i32::MAX), Some(185));
}

#[test]
fn rune_rarity_matches_original_single_contribution() {
    for (rarity, expected) in [(0, 6), (1, 12), (2, 18), (3, 24), (4, 24)] {
        assert_eq!(rune_rarity_fame(rarity), Some(expected));
    }
    assert_eq!(rune_rarity_fame(i32::MAX - 1), Some(24));
    assert_eq!(rune_rarity_fame(i32::MAX), None);
}

#[test]
fn negative_observations_remain_outside_the_closed_domain() {
    for rarity in [i32::MIN, -2, -1] {
        assert_eq!(talisman_rarity_fame(rarity), None);
        assert_eq!(rune_rarity_fame(rarity), None);
    }
}
