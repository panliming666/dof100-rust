//! Descriptive type102 monthly limits from the original CN100 source.
//! No purchase plan, price, payment, award, expiry mutation or account authority.

use crate::FatigueDay;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonthlyProductDescription {
    pub product: u32,
    pub item: u32,
    pub items_per_offer: u8,
    pub account_monthly_limit: u8,
    /// Original template classification, not an expiry observation of an item instance.
    pub item_expires_at_service_month: bool,
}

/// Exact type102 products in original CharStore.MonthlyCashItems.cs
/// (3db1058) and CashShopCatalog.cs (894dd65). MonthlyCashItem in the
/// former explicitly classifies the four expiring templates; 106044 is
/// the permanent exception, not the similarly named 490710135.
pub const fn monthly_product_description(product: u32) -> Option<MonthlyProductDescription> {
    let (item, expires) = match product {
        106043 => (490710134, true),
        106044 => (490706390, false),
        106045 => (490710136, true),
        106047 => (490710138, true),
        106048 => (490710139, true),
        _ => return None,
    };
    Some(MonthlyProductDescription {
        product,
        item,
        items_per_offer: 1,
        account_monthly_limit: 1,
        item_expires_at_service_month: expires,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonthlyObservationError {
    UnknownProduct,
    InvalidDate,
    UnknownHistory,
    ChangedServiceMonth,
}

/// A Gregorian service-month identity, not a real purchase record.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ServiceMonth {
    year: u16,
    month: u8,
}

const fn days_before_year(year: u16) -> i64 {
    let previous = year as i64 - 1;
    365 * previous + previous / 4 - previous / 100 + previous / 400
}

impl ServiceMonth {
    pub fn new(year: u16, month: u8) -> Result<Self, MonthlyObservationError> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(MonthlyObservationError::InvalidDate);
        }
        Ok(Self { year, month })
    }

    /// Original CashShopMonth: UTC+08:00 then subtract six hours,
    /// equivalent to the existing FatigueDay boundary at UTC 22:00.
    /// Reject UTC instants for which either original DateTimeOffset operation
    /// (+08:00 offset or subtracting six hours) is unrepresentable.
    pub fn from_unix_seconds(at: i64) -> Result<Self, MonthlyObservationError> {
        if !(-62_135_575_200..=253_402_271_999).contains(&at) {
            return Err(MonthlyObservationError::InvalidDate);
        }
        // Gregorian ordinal with 0001-01-01 as zero.
        let ordinal = FatigueDay::from_unix_seconds(at).ordinal() + 719_162;
        // Binary search the greatest valid year start; bounded by .NET's
        // original DateTimeOffset calendar (years 1 through 9999).
        let (mut lo, mut hi) = (1u16, 10_000u16);
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if days_before_year(mid) <= ordinal {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut day_in_year = ordinal - days_before_year(lo);
        let leap = lo % 4 == 0 && (lo % 100 != 0 || lo % 400 == 0);
        let lengths = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        for (index, length) in lengths.into_iter().enumerate() {
            if day_in_year < length {
                let month =
                    u8::try_from(index + 1).map_err(|_| MonthlyObservationError::InvalidDate)?;
                return Self::new(lo, month);
            }
            day_in_year -= length;
        }
        Err(MonthlyObservationError::InvalidDate)
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }
}

/// From an independently complete trusted observation for this one
/// product, not a default value, user input or persisted account proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonthlyPurchaseHistoryObservation {
    Unknown,
    Complete {
        previous_month: Option<ServiceMonth>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonthlyOpportunityObservation {
    pub month: ServiceMonth,
    pub remaining: u8,
}

/// Descriptive count only, aligned to the original monthly stamp comparison.
/// A result of one does not authorize any purchase, payment or award.
pub fn observe_monthly_opportunity(
    product: u32,
    captured_unix_seconds: i64,
    current_unix_seconds: i64,
    history: MonthlyPurchaseHistoryObservation,
) -> Result<MonthlyOpportunityObservation, MonthlyObservationError> {
    let description =
        monthly_product_description(product).ok_or(MonthlyObservationError::UnknownProduct)?;
    let month = ServiceMonth::from_unix_seconds(captured_unix_seconds)?;
    if month != ServiceMonth::from_unix_seconds(current_unix_seconds)? {
        return Err(MonthlyObservationError::ChangedServiceMonth);
    }
    let MonthlyPurchaseHistoryObservation::Complete { previous_month } = history else {
        return Err(MonthlyObservationError::UnknownHistory);
    };
    let remaining = if previous_month.is_some_and(|prior| prior >= month) {
        0
    } else {
        description.account_monthly_limit
    };
    Ok(MonthlyOpportunityObservation { month, remaining })
}
