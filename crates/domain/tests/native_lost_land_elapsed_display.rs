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

#[test]
fn original_observed_notice_reports_current_period_then_warning_once() {
    use dof100_domain::native_lost_land_route_metadata::{
        ObservedLandNotice, ObservedNoticeHistory, observed_notice_delta,
    };
    let history = |period, warning| Some(ObservedNoticeHistory { period, warning });
    let night = observed_notice_delta(120_000, history(0, 0)).unwrap();
    assert_eq!(
        night.notices,
        [
            Some(ObservedLandNotice::Period(display(120_000).unwrap())),
            None,
        ]
    );
    assert_eq!(night.observed_next, history(1, 0).unwrap());

    let first_five = observed_notice_delta(25 * 60_000, history(1, 0)).unwrap();
    assert_eq!(
        first_five.notices,
        [
            Some(ObservedLandNotice::Period(display(25 * 60_000).unwrap())),
            Some(ObservedLandNotice::MinuteWarning(5)),
        ]
    );
    let repeated = observed_notice_delta(25 * 60_000 + 1, Some(first_five.observed_next)).unwrap();
    assert_eq!(repeated.notices, [None, None]);
    assert_eq!(repeated.observed_next, first_five.observed_next);
    let skipped = observed_notice_delta(29 * 60_000, history(1, 0)).unwrap();
    assert_eq!(
        skipped.notices,
        [
            Some(ObservedLandNotice::Period(display(29 * 60_000).unwrap())),
            Some(ObservedLandNotice::MinuteWarning(1)),
        ]
    ); // No invented five-minute warning.
    let first_one = observed_notice_delta(29 * 60_000, Some(first_five.observed_next)).unwrap();
    assert_eq!(first_one, skipped);
    assert_eq!(
        observed_notice_delta(29 * 60_000 + 1, Some(first_one.observed_next))
            .unwrap()
            .notices,
        [None, None]
    );
}

#[test]
fn observed_notice_has_no_candidate_for_unknown_or_inconsistent_history() {
    use dof100_domain::native_lost_land_route_metadata::{
        ObservedNoticeHistory, observed_notice_delta,
    };
    let history = |period, warning| Some(ObservedNoticeHistory { period, warning });
    assert!(observed_notice_delta(0, None).is_none());
    assert!(observed_notice_delta(-1, history(0, 0)).is_none());
    assert!(observed_notice_delta(1_800_000, history(14, 1)).is_none());
    assert!(observed_notice_delta(120_000, history(2, 0)).is_none());
    assert!(observed_notice_delta(120_000, history(1, 4)).is_none());
    assert!(observed_notice_delta(24 * 60_000, history(12, 5)).is_none());
    assert!(observed_notice_delta(25 * 60_000, history(12, 1)).is_none());
}

#[test]
fn published_time_result_uses_fixed_duration_not_observed_overshoot() {
    use dof100_domain::native_lost_land_route_metadata::{
        ObservedTimedLandResult, compare_observed_timed_result as compare,
    };
    let observed = ObservedTimedLandResult {
        observed_elapsed_ms: 1_800_000,
        reported_elapsed_ms: 1_800_000,
        member_count: 1,
        member_elapsed_ms: 1_800_000,
        rank_point: 0,
        ordinary_reward_displayed: false,
    };
    for elapsed in [1_800_000, 1_800_001, 1_860_000] {
        assert_eq!(
            compare(Some(ObservedTimedLandResult {
                observed_elapsed_ms: elapsed,
                ..observed
            })),
            Some(true)
        );
    }
    for mismatch in [
        ObservedTimedLandResult {
            observed_elapsed_ms: 1_799_999,
            ..observed
        },
        ObservedTimedLandResult {
            reported_elapsed_ms: 1_800_001,
            ..observed
        },
        ObservedTimedLandResult {
            member_elapsed_ms: 1_800_001,
            ..observed
        },
        ObservedTimedLandResult {
            member_count: 2,
            ..observed
        },
        ObservedTimedLandResult {
            rank_point: 1,
            ..observed
        },
        ObservedTimedLandResult {
            ordinary_reward_displayed: true,
            ..observed
        },
    ] {
        assert_eq!(compare(Some(mismatch)), Some(false));
    }
    assert_eq!(compare(None), None);
    assert_eq!(
        compare(Some(ObservedTimedLandResult {
            observed_elapsed_ms: -1,
            ..observed
        })),
        None
    );
}
