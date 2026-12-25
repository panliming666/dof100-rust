//! Descriptive original Palace ordinary weekly limit for one exact item.
//! No purchase candidate, price, payment, award or persisted observation.

use crate::FatigueDay;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PalaceWeeklyDescription {
    pub shop: u32,
    pub item: u32,
    pub account_weekly_limit: u8,
}

/// Original CharStore.WeeklyShops.cs (24f929e): only this exact limited
/// Palace offer uses DungeonCountsWeek; the neighboring offers are monthly.
pub const fn palace_weekly_description(shop: u32, item: u32) -> Option<PalaceWeeklyDescription> {
    if shop == 100000305 && item == 490015998 {
        Some(PalaceWeeklyDescription {
            shop,
            item,
            account_weekly_limit: 3,
        })
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PalaceWeeklyObservationError {
    UnknownOffer,
    InvalidServiceDate,
    UnknownHistory,
    InvalidHistory,
    ContradictoryFutureHistory,
    ChangedServiceWeek,
}

/// Original Thursday 06:00 Beijing week, expressed as the Gregorian
/// ordinal day of its Thursday. Not the unrelated Saturday raid week.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PalaceServiceWeek {
    thursday: i64,
}

impl PalaceServiceWeek {
    /// Original DungeonCountsWeek (CharStore.DungeonCounts.cs, aad05864):
    /// UTC+08 minus six hours; take the date of the preceding Thursday.
    pub fn from_unix_seconds(at: i64) -> Result<Self, PalaceWeeklyObservationError> {
        // DateTimeOffset.FromUnixTimeSeconds and its UTC+08 conversion
        // must both fit the original Gregorian calendar.
        if !(-62_135_596_800..=253_402_271_999).contains(&at) {
            return Err(PalaceWeeklyObservationError::InvalidServiceDate);
        }
        let day = FatigueDay::from_unix_seconds(at).ordinal();
        // Unix day zero (1970-01-01) is Thursday.
        Self::from_thursday_ordinal(day - day.rem_euclid(7))
    }

    /// A known original week identity; reject unknown weekdays or dates
    /// outside the .NET Gregorian calendar used by the source.
    pub fn from_thursday_ordinal(thursday: i64) -> Result<Self, PalaceWeeklyObservationError> {
        if !(-719_162..=2_932_896).contains(&thursday) || thursday.rem_euclid(7) != 0 {
            return Err(PalaceWeeklyObservationError::InvalidServiceDate);
        }
        Ok(Self { thursday })
    }

    pub const fn thursday_ordinal(self) -> i64 {
        self.thursday
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PalaceWeeklyCounterObservation {
    pub week: PalaceServiceWeek,
    pub used: i32,
}

/// Explicit complete trusted source history for this exact offer only.
/// An unknown observation is not a missing entry in a known counter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PalaceWeeklyHistoryObservation {
    Unknown,
    Complete {
        prior: Option<PalaceWeeklyCounterObservation>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PalaceWeeklyOpportunityObservation {
    pub week: PalaceServiceWeek,
    pub remaining: u8,
}

/// Read-only interpretation of an independently complete observation.
/// No eligibility, asset or account authority. A contradictory future
/// history or changed observation week is rejected rather than treated
/// as a reset; this is not the original execution or a proposed purchase.
pub fn observe_palace_weekly_opportunity(
    shop: u32,
    item: u32,
    captured_unix_seconds: i64,
    current_unix_seconds: i64,
    history: PalaceWeeklyHistoryObservation,
) -> Result<PalaceWeeklyOpportunityObservation, PalaceWeeklyObservationError> {
    use PalaceWeeklyObservationError as E;
    let description = palace_weekly_description(shop, item).ok_or(E::UnknownOffer)?;
    let week = PalaceServiceWeek::from_unix_seconds(captured_unix_seconds)?;
    if week != PalaceServiceWeek::from_unix_seconds(current_unix_seconds)? {
        return Err(E::ChangedServiceWeek);
    }
    let PalaceWeeklyHistoryObservation::Complete { prior } = history else {
        return Err(E::UnknownHistory);
    };
    let used = if let Some(previous) = prior {
        if !(0..=i32::from(description.account_weekly_limit)).contains(&previous.used) {
            return Err(E::InvalidHistory);
        }
        if previous.week > week {
            return Err(E::ContradictoryFutureHistory);
        }
        if previous.week == week {
            u8::try_from(previous.used).map_err(|_| E::InvalidHistory)?
        } else {
            0
        }
    } else {
        0
    };
    Ok(PalaceWeeklyOpportunityObservation {
        week,
        remaining: description.account_weekly_limit - used,
    })
}
