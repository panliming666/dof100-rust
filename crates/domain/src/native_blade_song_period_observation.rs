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
