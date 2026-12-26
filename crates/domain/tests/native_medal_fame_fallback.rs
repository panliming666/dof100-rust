use dof100_domain::native_medal_metadata::observed_medal_fame_fallback;

#[test]
fn six_original_fallback_rarities_keep_the_exact_source_points() {
    for (rarity, points) in [(0, 20), (1, 40), (2, 60), (3, 80), (6, 100), (4, 120)] {
        let observed = observed_medal_fame_fallback(rarity);
        assert_eq!((observed.points, observed.missing), (points, false));
    }
}

#[test]
fn other_raw_rarities_have_zero_points_and_mark_missing() {
    for rarity in -16..=16 {
        if [0, 1, 2, 3, 4, 6].contains(&rarity) {
            continue;
        }
        let observed = observed_medal_fame_fallback(rarity);
        assert_eq!((observed.points, observed.missing), (0, true));
    }
    for rarity in [i32::MIN, 5, i32::MAX] {
        let observed = observed_medal_fame_fallback(rarity);
        assert_eq!((observed.points, observed.missing), (0, true));
    }
}
