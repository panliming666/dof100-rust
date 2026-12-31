use dof100_domain::native_soul_rush_observation::{
    ObservedSoulRushProgress, observe_progress, observe_room,
};

#[test]
fn exact_source_rank_thresholds_and_bounded_report_millis() {
    // Synthetic values for the source arithmetic only, never combat facts.
    for (score, rank) in [
        (0, 0),
        (19, 0),
        (20, 1),
        (39, 1),
        (40, 2),
        (64, 2),
        (65, 3),
        (99, 3),
        (100, 4),
        (110, 4),
    ] {
        let actual = observe_progress(Some(ObservedSoulRushProgress {
            score,
            elapsed_ms: 10,
        }))
        .unwrap();
        assert_eq!(
            (actual.score, actual.rank, actual.reported_ms),
            (score, rank, 10)
        );
    }
    for (elapsed_ms, report) in [
        (0, 1),
        (1, 1),
        (119_999, 119_999),
        (120_000, 120_000),
        (120_001, 120_000),
        (i64::MAX, 120_000),
    ] {
        assert_eq!(
            observe_progress(Some(ObservedSoulRushProgress {
                score: 40,
                elapsed_ms,
            }))
            .unwrap()
            .reported_ms,
            report
        );
    }
    assert!(observe_progress(None).is_none());
    assert!(
        observe_progress(Some(ObservedSoulRushProgress {
            score: -1,
            elapsed_ms: 1,
        }))
        .is_none()
    );
    assert!(
        observe_progress(Some(ObservedSoulRushProgress {
            score: 0,
            elapsed_ms: -1,
        }))
        .is_none()
    );
}

#[test]
fn room_index_is_row_major_but_source_map_is_column_major() {
    // All mathematical coordinates, not a runtime room load or actor.
    for x in 0..5_u8 {
        for y in 0..5_u8 {
            let index = y * 5 + x;
            let map = 550_125 + 5 * u32::from(x) + u32::from(y);
            let room = observe_room(index, map).unwrap();
            assert_eq!((room.index, room.map, room.x, room.y), (index, map, x, y));
            if x != y {
                assert!(observe_room(index, 550_125 + u32::from(index)).is_none());
            }
        }
    }
    assert_eq!(observe_room(12, 550_137).unwrap().index, 12);
    assert!(observe_room(25, 550_150).is_none());
    assert!(observe_room(255, 0).is_none());
    assert!(observe_room(0, 550_124).is_none());
}

#[test]
fn observed_record_comparison_keeps_each_difficulty_best_and_highest_independent() {
    use dof100_domain::native_soul_rush_observation::{
        ObservedSoulRushDifficulty as Diff, ObservedSoulRushRecordComparison as Seen,
        ObservedSoulRushRecords as Stats, compare_observed_records as compare,
    };
    // Synthetic statistics comparison only, not a result or reward producer.
    let before = Stats {
        normal_score: 20,
        normal_best_ms: 0,
        hard_score: 100,
        hard_best_ms: 10_000,
    };
    let observed = |difficulty, score, elapsed_ms, before, after| Seen {
        difficulty,
        progress: ObservedSoulRushProgress { score, elapsed_ms },
        before,
        after,
    };
    let ordinary = Stats {
        normal_score: 65,
        ..before
    };
    assert_eq!(
        compare(Some(observed(Diff::Normal, 65, 5_000, before, ordinary))),
        Some(true)
    );
    let first_best = Stats {
        normal_score: 100,
        normal_best_ms: 8_000,
        ..ordinary
    };
    assert_eq!(
        compare(Some(observed(
            Diff::Normal,
            100,
            8_000,
            ordinary,
            first_best
        ))),
        Some(true)
    );
    let higher_slower = Stats {
        normal_score: 105,
        ..first_best
    };
    assert_eq!(
        compare(Some(observed(
            Diff::Normal,
            105,
            9_000,
            first_best,
            higher_slower
        ))),
        Some(true)
    );
    let hard_faster = Stats {
        hard_best_ms: 9_000,
        ..higher_slower
    };
    assert_eq!(
        compare(Some(observed(
            Diff::Hard,
            100,
            9_000,
            higher_slower,
            hard_faster
        ))),
        Some(true)
    );
    assert_eq!(
        compare(Some(observed(
            Diff::Normal,
            100,
            9_000,
            higher_slower,
            hard_faster
        ))),
        Some(false)
    );
    assert_eq!(
        compare(Some(observed(
            Diff::Normal,
            65,
            5_000,
            before,
            Stats {
                normal_score: 65,
                normal_best_ms: 5_000,
                ..before
            }
        ))),
        Some(false)
    );
}

#[test]
fn observed_record_comparison_has_no_candidate_for_unknown_or_rank_zero() {
    use dof100_domain::native_soul_rush_observation::{
        ObservedSoulRushDifficulty as Diff, ObservedSoulRushRecordComparison as Seen,
        ObservedSoulRushRecords as Stats, compare_observed_records as compare,
    };
    let stats = Stats {
        normal_score: 0,
        normal_best_ms: 0,
        hard_score: 0,
        hard_best_ms: 0,
    };
    let rank_zero = Seen {
        difficulty: Diff::Normal,
        progress: ObservedSoulRushProgress {
            score: 0,
            elapsed_ms: 120_000,
        },
        before: stats,
        after: stats,
    };
    assert_eq!(compare(None), None);
    assert_eq!(compare(Some(rank_zero)), None);
    assert_eq!(
        compare(Some(Seen {
            progress: ObservedSoulRushProgress {
                score: 100,
                elapsed_ms: 0
            },
            ..rank_zero
        })),
        None
    );
    assert_eq!(
        compare(Some(Seen {
            progress: ObservedSoulRushProgress {
                score: 100,
                elapsed_ms: 120_001
            },
            ..rank_zero
        })),
        None
    );
}

#[test]
fn observed_records_compare_original_signed_history_without_normalizing_it() {
    use dof100_domain::native_soul_rush_observation::{
        ObservedSoulRushDifficulty as Diff, ObservedSoulRushRecordComparison as Seen,
        ObservedSoulRushRecords as Stats, compare_observed_records as compare,
    };
    let before = Stats {
        normal_score: -5,
        normal_best_ms: -7,
        hard_score: -9,
        hard_best_ms: 120_001,
    };
    let observed = Seen {
        difficulty: Diff::Normal,
        progress: ObservedSoulRushProgress {
            score: 100,
            elapsed_ms: 1,
        },
        before,
        after: Stats {
            normal_score: 100,
            ..before
        },
    };
    // Math.Min(prior, reported) preserves even a negative existing best.
    assert_eq!(compare(Some(observed)), Some(true));
    assert_eq!(
        compare(Some(Seen {
            after: Stats {
                normal_score: 100,
                normal_best_ms: 0,
                ..before
            },
            ..observed
        })),
        Some(false)
    );
    let hard = Seen {
        difficulty: Diff::Hard,
        after: Stats {
            hard_score: 100,
            hard_best_ms: 1,
            ..before
        },
        ..observed
    };
    assert_eq!(compare(Some(hard)), Some(true));
    assert_eq!(
        compare(Some(Seen {
            progress: ObservedSoulRushProgress {
                score: 65,
                elapsed_ms: 10
            },
            after: Stats {
                hard_score: 65,
                ..before
            },
            ..hard
        })),
        Some(true)
    );
}
