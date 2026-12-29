//! Pure joint original date-key observation, with no business state.
use dof100_domain::{
    FatigueDay,
    native_blade_song_period_observation::{
        BladeSongPeriodObservation, SavedPeriodRelation::*, observe_blade_song_periods,
    },
    native_weekly_palace_limit::PalaceServiceWeek,
};

fn at(day: i64) -> i64 {
    day * 86400 - 7200
}

#[test]
fn original_joint_day_week_relations() {
    let cases = [
        (None, None, at(14), Absent, Absent),
        (Some(13), Some(7), at(14) - 1, Same, Same),
        (Some(13), Some(7), at(14), Older, Older),
        (Some(14), Some(14), at(14), Same, Same),
        (Some(15), Some(21), at(14), Future, Future),
        (Some(13), Some(14), at(14), Older, Same),
        (Some(15), Some(7), at(14), Future, Older),
        (Some(14), None, at(14), Same, Absent),
    ];
    for (day, week, now, expected_day, expected_week) in cases {
        let day = day.map(FatigueDay::from_ordinal);
        let week = week.map(|value| PalaceServiceWeek::from_thursday_ordinal(value).unwrap());
        assert_eq!(
            observe_blade_song_periods(day, week, now),
            Some(BladeSongPeriodObservation {
                day: expected_day,
                week: expected_week,
            })
        );
    }
    assert!(observe_blade_song_periods(None, None, -1).is_none());
    assert!(observe_blade_song_periods(Some(FatigueDay::from_ordinal(-1)), None, at(14)).is_none());
}
