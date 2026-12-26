use dof100_domain::native_lost_land_route_metadata::observed_elapsed_display as display;

#[test]
fn original_elapsed_display_matches_all_minute_and_day_night_boundaries() {
    // Exact original arithmetic, evaluated independently for synthetic values.
    for minute in 0..=30_i64 {
        let at = minute * 60_000;
        for elapsed in [at - 1, at, at + 1] {
            if !(0..1_800_000).contains(&elapsed) {
                assert!(display(elapsed).is_none());
                continue;
            }
            let period = elapsed / 120_000;
            let remaining = (1_800_000 - elapsed + 59_999) / 60_000;
            let expected = if period % 2 == 1 { "夜晚" } else { "白天" };
            let found = display(elapsed).unwrap();
            assert_eq!(i64::from(found.source_period), period);
            assert_eq!(found.phase_label, expected);
            assert_eq!(i64::from(found.remaining_minutes), remaining);
        }
    }
}

#[test]
fn exact_source_examples_and_outside_observation_rejection() {
    for (elapsed, period, label, minutes) in [
        (0, 0, "白天", 30),
        (119_999, 0, "白天", 29),
        (120_000, 1, "夜晚", 28),
        (240_000, 2, "白天", 26),
        (1_799_999, 14, "白天", 1),
    ] {
        let row = display(elapsed).unwrap();
        assert_eq!(
            (row.source_period, row.phase_label, row.remaining_minutes),
            (period, label, minutes)
        );
    }
    for outside in [i64::MIN, -1, 1_800_000, 1_800_001, i64::MAX] {
        assert!(display(outside).is_none());
    }
}
