use dof100_domain::raid_admission::RaidTimerView;

#[test]
fn remaining_ticks_match_every_source_second_boundary() {
    const TICKS_PER_SECOND: i64 = 10_000_000;
    for second in 0..=3600 {
        let ticks = i64::from(second) * TICKS_PER_SECOND;
        for offset in [-1, 0, 1] {
            let remaining = ticks + offset;
            let raw = remaining as f64 / TICKS_PER_SECOND as f64;
            let source = raw.ceil().clamp(0.0, 3600.0) as u32;
            assert_eq!(
                RaidTimerView::cosmo_fiend_remaining_display_seconds(remaining),
                source
            );
        }
    }
}

#[test]
fn remaining_ticks_saturate_without_overflow() {
    for (ticks, expected) in [
        (i64::MIN, 0),
        (-1, 0),
        (0, 0),
        (1, 1),
        (9_999_999, 1),
        (10_000_000, 1),
        (10_000_001, 2),
        (18_000_000_000, 1800),
        (36_000_000_000, 3600),
        (i64::MAX, 3600),
    ] {
        assert_eq!(
            RaidTimerView::cosmo_fiend_remaining_display_seconds(ticks),
            expected
        );
    }
}
