//! Source HoneyBook online-time rules only. No claim or mail operation.
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const STEP: i64 = 1_800_000;
const FULL: i64 = 4 * STEP;
const DAY_SECONDS: i64 = 86_400;
const SERVICE_OFFSET: i64 = 7_200;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub(crate) struct Book {
    pub through: i64,
    pub day: i32,
    pub elapsed: i64,
    daily_taken: i32,
    pub days: i32,
    period_taken: i32,
    daily_recipients: Option<Vec<i32>>,
    period_recipients: Option<Vec<i32>>,
}

impl Book {
    pub(crate) fn read(value: &Value) -> Result<Self, StoreError> {
        let book: Self =
            serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord)?;
        if book.through < 0
            || book.day < -1
            || !(0..=FULL).contains(&book.elapsed)
            || !(0..=20).contains(&book.days)
            || (book.day == -1 && (book.through != 0 || book.elapsed != 0 || book.days != 0))
            || book.daily_taken != 0
            || book.period_taken != 0
            || book.daily_recipients.is_some()
            || book.period_recipients.is_some()
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(book)
    }

    fn at(&self, day: i32) -> Self {
        let mut next = self.clone();
        if day > next.day {
            next.day = day;
            next.elapsed = 0;
            next.daily_taken = 0;
            next.daily_recipients = None;
        }
        next
    }

    pub(crate) fn project(&self, at: i64) -> Result<Self, StoreError> {
        let day = crate::journey::service_day(at.div_euclid(1000))?;
        if day < self.day {
            return Err(StoreError::InvalidRecord);
        }
        Ok(self.at(day))
    }

    /// Source caps the daily elapsed and counts a full day exactly once.
    /// Through is the shared account watermark for overlapping samples.
    pub(crate) fn credit(&self, start: i64, end: i64) -> Result<Self, StoreError> {
        if start < 0 || end < start {
            return Err(StoreError::InvalidRecord);
        }
        let mut first = start.max(self.through);
        let mut book = self.clone();
        while first < end {
            let seconds = first.div_euclid(1000);
            let day = crate::journey::service_day(seconds)?;
            if day < book.day {
                break;
            }
            book = book.at(day);
            let reset = seconds
                .checked_add(SERVICE_OFFSET)
                .and_then(|v| v.div_euclid(DAY_SECONDS).checked_add(1))
                .and_then(|v| v.checked_mul(DAY_SECONDS))
                .and_then(|v| v.checked_sub(SERVICE_OFFSET))
                .and_then(|v| v.checked_mul(1000))
                .ok_or(StoreError::InvalidRecord)?;
            let last = end.min(reset);
            if last <= first {
                return Err(StoreError::InvalidRecord);
            }
            let elapsed = FULL.min(
                book.elapsed
                    .checked_add(last - first)
                    .ok_or(StoreError::InvalidRecord)?,
            );
            if book.elapsed < FULL && elapsed >= FULL {
                book.days = 20.min(book.days + 1);
            }
            book.through = last;
            book.elapsed = elapsed;
            first = last;
        }
        Ok(book)
    }

    /// Claim and high-tier display remain closed. Actual elapsed still persists.
    pub(crate) fn short_window(&self) -> bool {
        self.elapsed < STEP && self.days == 0
    }

    pub(crate) fn next_due(&self, now: u64) -> Option<u64> {
        let seconds = i64::try_from(now / 1000).ok()?;
        let reset = seconds
            .checked_add(SERVICE_OFFSET)?
            .div_euclid(DAY_SECONDS)
            .checked_add(1)?
            .checked_mul(DAY_SECONDS)?
            .checked_sub(SERVICE_OFFSET)?
            .checked_mul(1000)?;
        let wait = u64::try_from((STEP - self.elapsed % STEP).min(60_000)).ok()?;
        Some(now.checked_add(wait)?.min(u64::try_from(reset).ok()?))
    }

    pub(crate) fn short_body(&self) -> Option<Vec<u8>> {
        if !self.short_window() {
            return None;
        }
        let mut body = vec![0; 52];
        body[..4].copy_from_slice(&((self.elapsed / 1000) as i32).to_le_bytes());
        body[5..9].copy_from_slice(&self.daily_taken.to_le_bytes());
        body[9..13].copy_from_slice(&self.days.to_le_bytes());
        body[14..18].copy_from_slice(&self.period_taken.to_le_bytes());
        Some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn empty() -> Book {
        Book::read(&json!({
            "Through":0,"Day":-1,"Elapsed":0,"DailyTaken":0,"Days":0,
            "PeriodTaken":0,"DailyRecipients":null,"PeriodRecipients":null
        }))
        .unwrap()
    }

    // These synthetic times exercise only the pure source rule, never a
    // live account, source clock, runtime shortcut or claim.
    const START: i64 = 1_798_300_800_000;
    #[test]
    fn account_watermark_does_not_credit_an_overlap_twice() {
        let first = empty().credit(START, START + 900).unwrap();
        let repeated = first.credit(START, START + 900).unwrap();
        assert_eq!(first, repeated);
        let next = repeated.credit(START + 400, START + 1300).unwrap();
        assert_eq!(next.elapsed, 1300);
        assert_eq!(next.through, START + 1300);
    }

    #[test]
    fn service_day_boundary_keeps_only_next_day_elapsed() {
        let offset = SERVICE_OFFSET * 1000;
        let length = DAY_SECONDS * 1000;
        let reset = ((START + offset) / length + 1) * length - offset;
        let book = empty().credit(reset - 500, reset + 700).unwrap();
        assert_eq!(book.elapsed, 700);
        assert_eq!(book.through, reset + 700);
        assert_eq!(book.day, crate::journey::service_day(reset / 1000).unwrap());
        assert_eq!(book.days, 0);
    }

    #[test]
    fn complete_day_is_capped_and_counted_once_without_claiming() {
        let offset = SERVICE_OFFSET * 1000;
        let length = DAY_SECONDS * 1000;
        let reset = ((START + offset) / length + 1) * length - offset;
        let book = empty().credit(reset, reset + FULL + 100).unwrap();
        assert_eq!(book.elapsed, FULL);
        assert_eq!(book.days, 1);
        assert!(!book.short_window());
        assert!(book.short_body().is_none());
        let over = book.credit(reset + FULL, reset + FULL + 1000).unwrap();
        assert_eq!(over.days, 1);
        let later = over.credit(reset + length, reset + length + FULL).unwrap();
        assert_eq!(later.days, 2);
    }

    #[test]
    fn unknown_claim_state_remains_rejected_and_projection_is_read_only() {
        let book = empty().credit(START, START + 1000).unwrap();
        assert_eq!(book.short_body().unwrap().len(), 52);
        let projected = book.project(START + DAY_SECONDS * 1000).unwrap();
        assert_eq!(projected.elapsed, 0);
        assert_eq!(book.elapsed, 1000);
        let mut value = serde_json::to_value(&book).unwrap();
        value["DailyTaken"] = json!(1);
        assert!(Book::read(&value).is_err());
        assert!(book.credit(START + 1, START).is_err());
    }
    #[test]
    fn explicit_honey_only_profile_does_not_enable_other_activities() {
        use crate::journey_schedule::JourneySchedule;
        let profile = json!({"Revision":1,"MasterEnabled":true,"Events":[
            {"Id":313,"Name":"synthetic online","Enabled":true},
            {"Id":2403,"Name":"synthetic other","Enabled":false}
        ]});
        let schedule = JourneySchedule::from_shared_json(&profile.to_string()).unwrap();
        assert!(schedule.honey_enabled && !schedule.enabled && !schedule.weekly_enabled);
        let mut disabled = profile.clone();
        disabled["MasterEnabled"] = json!(false);
        assert!(
            !JourneySchedule::from_shared_json(&disabled.to_string())
                .unwrap()
                .honey_enabled
        );
        let mut mixed = profile.clone();
        mixed["Events"][1]["Enabled"] = json!(true);
        assert!(JourneySchedule::from_shared_json(&mixed.to_string()).is_err());
        let mut missing = profile;
        missing["Events"].as_array_mut().unwrap().pop();
        assert!(JourneySchedule::from_shared_json(&missing.to_string()).is_err());
    }
}
