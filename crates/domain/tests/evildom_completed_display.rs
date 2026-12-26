use dof100_domain::raid_admission::RaidTimerView;

#[test]
fn completed_display_overrides_even_positive_remaining_ticks() {
    for ticks in [1, 10_000_000, 30_000_000_000, i64::MAX] {
        assert!(RaidTimerView::evildom_remaining_display_seconds(ticks) > 0);
        assert_eq!(
            RaidTimerView::evildom_observed_remaining_display_seconds(true, ticks),
            0
        );
    }
}

#[test]
fn supplied_completion_flag_preserves_active_calculation_and_boundaries() {
    for ticks in [
        i64::MIN,
        -1,
        0,
        1,
        9_999_999,
        10_000_000,
        10_000_001,
        29_999_999_999,
        30_000_000_000,
        30_000_000_001,
        i64::MAX,
    ] {
        assert_eq!(
            RaidTimerView::evildom_observed_remaining_display_seconds(false, ticks),
            RaidTimerView::evildom_remaining_display_seconds(ticks)
        );
        assert_eq!(
            RaidTimerView::evildom_observed_remaining_display_seconds(true, ticks),
            0
        );
    }
}
