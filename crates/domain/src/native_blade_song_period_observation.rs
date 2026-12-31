//! Detached A023 source calendar comparisons. Never updates activity state.
use crate::{FatigueDay, native_weekly_palace_limit::PalaceServiceWeek};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SavedPeriodRelation {
    Absent,
    Older,
    Same,
    Future,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BladeSongPeriodObservation {
    pub day: SavedPeriodRelation,
    pub week: SavedPeriodRelation,
}

fn relation(saved: Option<i64>, current: i64) -> SavedPeriodRelation {
    match saved {
        None => SavedPeriodRelation::Absent,
        Some(value) if value < current => SavedPeriodRelation::Older,
        Some(value) if value == current => SavedPeriodRelation::Same,
        Some(_) => SavedPeriodRelation::Future,
    }
}

/// Only canonical valid nonnegative date identities are observed. Their
/// ordinal order is the source's yyyyMMdd ordinal string order. Empty keys
/// stay distinct from existing older dates; no refresh or reset is implied.
pub fn observe_blade_song_periods(
    saved_day: Option<FatigueDay>,
    saved_week: Option<PalaceServiceWeek>,
    unix_seconds: i64,
) -> Option<BladeSongPeriodObservation> {
    if unix_seconds < 0 {
        return None;
    }
    let current_day = FatigueDay::from_unix_seconds(unix_seconds).ordinal();
    let current_week = PalaceServiceWeek::from_unix_seconds(unix_seconds)
        .ok()?
        .thursday_ordinal();
    let saved_day = saved_day.map(FatigueDay::ordinal);
    let saved_week = saved_week.map(PalaceServiceWeek::thursday_ordinal);
    if !(0..=2_932_896).contains(&current_day)
        || saved_day.is_some_and(|day| !(0..=2_932_896).contains(&day))
        || saved_week.is_some_and(|week| week < 0)
    {
        return None;
    }
    Some(BladeSongPeriodObservation {
        day: relation(saved_day, current_day),
        week: relation(saved_week, current_week),
    })
}

/// Source RefreshBladeSongProgress calendar branch only. Its outer existing
/// level100 and same-bound-member conditions are deliberately not modeled as
/// authorization here; below 100 the original 851 refresh does not run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCycleLabelChange {
    Preserve,
    InitializeMissing,
    AdvanceExisting,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BladeSongCycleObservation {
    pub day: ObservedCycleLabelChange,
    pub week: ObservedCycleLabelChange,
}

fn observed_cycle_label(relation: SavedPeriodRelation) -> ObservedCycleLabelChange {
    match relation {
        SavedPeriodRelation::Absent => ObservedCycleLabelChange::InitializeMissing,
        SavedPeriodRelation::Older => ObservedCycleLabelChange::AdvanceExisting,
        SavedPeriodRelation::Same | SavedPeriodRelation::Future => {
            ObservedCycleLabelChange::Preserve
        }
    }
}

/// The original ordinal comparison advances an empty label, but only an older
/// nonempty label corresponds to restarting its existing daily/weekly progress.
/// This detached observation does not perform a reset, set time or mutate a role.
pub fn observe_blade_song_cycle_labels(
    periods: BladeSongPeriodObservation,
) -> BladeSongCycleObservation {
    BladeSongCycleObservation {
        day: observed_cycle_label(periods.day),
        week: observed_cycle_label(periods.week),
    }
}

/// Observe whether the source calendar branch would restart an existing
/// mission row, assuming the outer source refresh actually ran. Permanent
/// rows are unchanged. Unknown types are not interpreted.
pub fn observe_existing_mission_cycle_restart(
    cycle: BladeSongCycleObservation,
    reset_type: u8,
) -> Option<bool> {
    match reset_type {
        0 => Some(false),
        1 => Some(cycle.day == ObservedCycleLabelChange::AdvanceExisting),
        2 => Some(cycle.week == ObservedCycleLabelChange::AdvanceExisting),
        _ => None,
    }
}

#[cfg(test)]
mod cycle_tests {
    use super::*;

    #[test]
    fn source_empty_older_same_future_labels_and_reset_scopes_are_distinct() {
        // fd72 GameServer.BladeSong.cs RefreshBladeSongProgress:
        // CompareOrdinal > 0 advances; only nonempty old keys restart.
        let cases = [
            (
                SavedPeriodRelation::Absent,
                ObservedCycleLabelChange::InitializeMissing,
                false,
            ),
            (
                SavedPeriodRelation::Older,
                ObservedCycleLabelChange::AdvanceExisting,
                true,
            ),
            (
                SavedPeriodRelation::Same,
                ObservedCycleLabelChange::Preserve,
                false,
            ),
            (
                SavedPeriodRelation::Future,
                ObservedCycleLabelChange::Preserve,
                false,
            ),
        ];
        for (day, expected_day, daily_restart) in cases {
            for (week, expected_week, weekly_restart) in cases {
                let periods = BladeSongPeriodObservation { day, week };
                let original = periods;
                let cycle = observe_blade_song_cycle_labels(periods);
                assert_eq!(
                    cycle,
                    BladeSongCycleObservation {
                        day: expected_day,
                        week: expected_week,
                    }
                );
                assert_eq!(
                    observe_existing_mission_cycle_restart(cycle, 0),
                    Some(false)
                );
                assert_eq!(
                    observe_existing_mission_cycle_restart(cycle, 1),
                    Some(daily_restart)
                );
                assert_eq!(
                    observe_existing_mission_cycle_restart(cycle, 2),
                    Some(weekly_restart)
                );
                assert_eq!(observe_existing_mission_cycle_restart(cycle, 3), None);
                assert_eq!(observe_existing_mission_cycle_restart(cycle, u8::MAX), None);
                assert_eq!(periods, original);
            }
        }
    }
}
