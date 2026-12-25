//! Source-defined type101 weekly descriptions; no purchase, payment or award.

use crate::FatigueDay;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MondayCashDescription {
    pub product: u32,
    pub item: u32,
    pub items_per_offer: u8,
    pub account_weekly_limit: u8,
    /// Original template classification, not an observation of instance expiry.
    pub item_is_monday_reset_template: bool,
}

/// Exact type101 products in CharStore.WeeklyCashBags.cs (a1e685b5)
/// and CashShopCatalog.cs (894dd65). The adjacent expiry-only templates
/// are not independently known purchases in this group.
pub const fn monday_cash_description(product: u32) -> Option<MondayCashDescription> {
    let (item, limit) = match product {
        106051 => (490710156, 2),
        106052 => (490710157, 2),
        106053 => (490710158, 1),
        106054 => (490710159, 1),
        106055 => (490710160, 1),
        _ => return None,
    };
    Some(MondayCashDescription {
        product,
        item,
        items_per_offer: 1,
        account_weekly_limit: limit,
        item_is_monday_reset_template: true,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MondayCashObservationError {
    UnknownProduct,
    InvalidServiceDate,
    UnknownHistory,
    InvalidHistory,
    ContradictoryFutureHistory,
    ChangedServiceWeek,
}

/// Monday 06:00 Beijing, not the Thursday Palace or Saturday raid calendar.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MondayServiceWeek {
    monday: i64,
}

impl MondayServiceWeek {
    /// Original ShopWeek in CharStore.KingContractBox.cs (1815dde5):
    /// UTC+08 minus six hours, then take the preceding Monday's date.
    pub fn from_unix_seconds(at: i64) -> Result<Self, MondayCashObservationError> {
        // Restrict observation to the original DateTimeOffset range with
        // headroom for its UTC+08 conversion and six-hour subtraction.
        if !(-62_135_575_200..=253_402_271_999).contains(&at) {
            return Err(MondayCashObservationError::InvalidServiceDate);
        }
        let day = FatigueDay::from_unix_seconds(at).ordinal();
        let elapsed = (day - 4).rem_euclid(7);
        if at - 21_600 - elapsed * 86_400 < -62_135_596_800 {
            return Err(MondayCashObservationError::InvalidServiceDate);
        }
        Self::from_monday_ordinal(day - elapsed)
    }

    pub fn from_monday_ordinal(monday: i64) -> Result<Self, MondayCashObservationError> {
        // Unix day four (1970-01-05) is Monday. Year one starts Monday.
        // Check bounds before arithmetic to avoid invalid date/overflow.
        if !(-719_162..=2_932_896).contains(&monday) || (monday - 4).rem_euclid(7) != 0 {
            return Err(MondayCashObservationError::InvalidServiceDate);
        }
        Ok(Self { monday })
    }

    pub const fn monday_ordinal(self) -> i64 {
        self.monday
    }
}

/// A complete trusted view of the original shared weekly stamp and this
/// product's item-keyed counter. The stamp is needed even when the item
/// is missing, since a future week stamp is contradictory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MondayCashHistoryObservation {
    Unknown,
    Complete {
        previous_week: Option<MondayServiceWeek>,
        item_used: Option<i32>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MondayCashOpportunityObservation {
    pub week: MondayServiceWeek,
    pub remaining: u8,
}

/// Read-only count from complete supplied evidence. No actual purchase
/// candidate, account/role proof, payment, item change or expiry action.
pub fn observe_monday_cash_opportunity(
    product: u32,
    captured_unix_seconds: i64,
    current_unix_seconds: i64,
    history: MondayCashHistoryObservation,
) -> Result<MondayCashOpportunityObservation, MondayCashObservationError> {
    use MondayCashObservationError as E;
    let description = monday_cash_description(product).ok_or(E::UnknownProduct)?;
    let week = MondayServiceWeek::from_unix_seconds(captured_unix_seconds)?;
    if week != MondayServiceWeek::from_unix_seconds(current_unix_seconds)? {
        return Err(E::ChangedServiceWeek);
    }
    let MondayCashHistoryObservation::Complete {
        previous_week,
        item_used,
    } = history
    else {
        return Err(E::UnknownHistory);
    };
    if previous_week.is_none() && item_used.is_some() {
        return Err(E::InvalidHistory);
    }
    if previous_week.is_some_and(|prior| prior > week) {
        return Err(E::ContradictoryFutureHistory);
    }
    let used = item_used.unwrap_or(0);
    if !(0..=i32::from(description.account_weekly_limit)).contains(&used) {
        return Err(E::InvalidHistory);
    }
    let remaining = if previous_week == Some(week) {
        description.account_weekly_limit - u8::try_from(used).map_err(|_| E::InvalidHistory)?
    } else {
        description.account_weekly_limit
    };
    Ok(MondayCashOpportunityObservation { week, remaining })
}
