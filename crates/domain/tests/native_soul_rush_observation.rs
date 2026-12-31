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
