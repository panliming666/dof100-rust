//! A041 fixed-source HoneyTime arithmetic/52-byte read-only projection.
//! A caller would need independent actual current-owner elapsed-time evidence.
//! No clock, timer sampler, authority, persistence, reward or dispatch here.
//! The existing verified first-30-minute runtime is not modified.
use crate::journey::service_day;
use crate::store::StoreError;

const STEP: i64 = 1_800_000;
const FULL: i64 = 4 * STEP;
const DAY: i64 = 86_400_000;
const SERVICE_OFFSET: i64 = 7_200_000;
// Bound this detached comparison to at most two consecutive days of input.
// No extrapolation of absent, offline or longer intervals.
const MAX_INTERVAL: i64 = 2 * DAY;
const MAX_MS: i64 = 253_402_300_799_999;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HoneyCounters {
    pub(crate) through: i64,
    pub(crate) day: i32,
    pub(crate) elapsed: i64,
    pub(crate) daily_taken: i32,
    pub(crate) days: i32,
    pub(crate) period_taken: i32,
    pub(crate) daily_recipients: Option<[u16; 4]>,
    pub(crate) period_recipients: Option<[u16; 4]>,
}

impl Default for HoneyCounters {
    fn default() -> Self {
        Self {
            through: 0,
            day: -1,
            elapsed: 0,
            daily_taken: 0,
            days: 0,
            period_taken: 0,
            daily_recipients: None,
            period_recipients: None,
        }
    }
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn source_day(ms: i64) -> Result<i32, StoreError> {
    if !(1..=MAX_MS).contains(&ms) {
        return Err(invalid());
    }
    service_day(ms / 1000)
}

fn next_boundary(ms: i64) -> Result<i64, StoreError> {
    ms.checked_add(SERVICE_OFFSET)
        .and_then(|v| v.div_euclid(DAY).checked_add(1))
        .and_then(|v| v.checked_mul(DAY))
        .and_then(|v| v.checked_sub(SERVICE_OFFSET))
        .ok_or_else(invalid)
}

impl HoneyCounters {
    fn validate(&self) -> Result<(), StoreError> {
        if self == &Self::default() {
            return Ok(());
        }
        if self.day < 0
            || !(0..=MAX_MS).contains(&self.through)
            || !(0..=FULL).contains(&self.elapsed)
            || !(0..=20).contains(&self.days)
            || self.elapsed == FULL && self.days == 0
            || !(0..=15).contains(&self.daily_taken)
            || !(0..=15).contains(&self.period_taken)
            || self.daily_taken & !((1 << (self.elapsed / STEP)) - 1) != 0
            || self.period_taken & !((1 << (self.days / 5)) - 1) != 0
        {
            return Err(invalid());
        }
        Ok(())
    }

    // Fixed source At: only the new service day's local fields reset.
    fn at(&mut self, day: i32) {
        if day > self.day {
            self.day = day;
            self.elapsed = 0;
            self.daily_taken = 0;
            self.daily_recipients = None;
        }
    }
}

/// Source HoneyBook.Credit, for an independently observed bounded interval.
/// This is prospective arithmetic only. It cannot mint evidence or rewards;
/// no caller may treat supplied timestamps as actual online time.
pub(crate) fn preview_credit(
    before: &HoneyCounters,
    start: i64,
    end: i64,
) -> Result<HoneyCounters, StoreError> {
    before.validate()?;
    source_day(start)?;
    source_day(end)?;
    let duration = end.checked_sub(start).ok_or_else(invalid)?;
    if !(0..=MAX_INTERVAL).contains(&duration) {
        return Err(invalid());
    }
    let mut book = before.clone();
    let mut first = start.max(book.through);
    while first < end {
        let day = source_day(first)?;
        if day < book.day {
            break;
        }
        book.at(day);
        let last = end.min(next_boundary(first)?);
        if last <= first {
            return Err(invalid());
        }
        let elapsed = FULL.min(book.elapsed.checked_add(last - first).ok_or_else(invalid)?);
        let complete = book.elapsed < FULL && elapsed == FULL;
        book.through = last;
        book.elapsed = elapsed;
        if complete {
            book.days = (book.days + 1).min(20);
        }
        first = last;
    }
    book.validate()?;
    Ok(book)
}

/// Read-only source N1294 body for a supplied observation time. The reset
/// is a temporary projection, never a persisted write or eligibility check.
pub(crate) fn preview_panel(before: &HoneyCounters, at: i64) -> Result<[u8; 52], StoreError> {
    before.validate()?;
    let observed_day = source_day(at)?;
    if observed_day < before.day {
        return Err(invalid());
    }
    let mut book = before.clone();
    book.at(observed_day);
    let mut body = [0; 52];
    body[..4].copy_from_slice(&((book.elapsed / 1000) as i32).to_le_bytes());
    body[5..9].copy_from_slice(&book.daily_taken.to_le_bytes());
    body[9..13].copy_from_slice(&book.days.to_le_bytes());
    body[14..18].copy_from_slice(&book.period_taken.to_le_bytes());
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic arithmetic boundaries, not a real online-time observation.
    fn boundary() -> i64 {
        next_boundary(1_800_000_000_000).unwrap()
    }

    #[test]
    fn first_full_day_once_and_prior_30m_unchanged() {
        let start = boundary() + 1000;
        let empty = HoneyCounters::default();
        let first = preview_credit(&empty, start, start + STEP).unwrap();
        assert_eq!(first.elapsed, STEP);
        assert_eq!(first.days, 0);
        let mut prior_panel = [0; 52];
        prior_panel[..4].copy_from_slice(&1800i32.to_le_bytes());
        assert_eq!(preview_panel(&first, start + STEP).unwrap(), prior_panel);
        let almost = preview_credit(&first, start + STEP, start + FULL - 1).unwrap();
        assert_eq!((almost.elapsed, almost.days), (FULL - 1, 0));
        let full = preview_credit(&almost, start + FULL - 1, start + FULL).unwrap();
        assert_eq!((full.elapsed, full.days), (FULL, 1));
        let repeated = preview_credit(&full, start, start + FULL).unwrap();
        assert_eq!(repeated, full);
        let later = preview_credit(&full, start + FULL, start + FULL + STEP).unwrap();
        assert_eq!((later.elapsed, later.days), (FULL, 1));
        assert_eq!(later.through, start + FULL + STEP);
        let panel = preview_panel(&later, later.through).unwrap();
        assert_eq!(&panel[..4], &7200i32.to_le_bytes());
        assert_eq!(&panel[9..13], &1i32.to_le_bytes());
        assert!(panel[4..9].iter().chain(&panel[13..]).all(|&b| b == 0));
    }

    #[test]
    fn split_partial_days_do_not_combine_and_claim_fields_are_independent() {
        let reset = boundary();
        let start = reset - STEP;
        let mut prior = preview_credit(&HoneyCounters::default(), start - STEP, start).unwrap();
        prior.days = 5;
        prior.daily_taken = 1;
        prior.daily_recipients = Some([7, 0, 0, 0]);
        prior.period_taken = 1;
        prior.period_recipients = Some([7, 0, 0, 0]);
        let same_day = preview_credit(&prior, start, reset).unwrap();
        assert_eq!((same_day.elapsed, same_day.days), (2 * STEP, 5));
        assert_eq!(same_day.daily_taken, 1);
        assert_eq!(same_day.daily_recipients, prior.daily_recipients);
        let next = preview_credit(&same_day, reset, reset + 2 * STEP).unwrap();
        assert_eq!((next.elapsed, next.days), (2 * STEP, 5));
        assert_eq!(next.daily_taken, 0);
        assert!(next.daily_recipients.is_none());
        assert_eq!(next.period_taken, prior.period_taken);
        assert_eq!(next.period_recipients, prior.period_recipients);
        let read = preview_panel(&same_day, reset).unwrap();
        assert_eq!(&read[..9], &[0; 9]);
        assert_eq!(&read[9..13], &5i32.to_le_bytes());
        assert_eq!(&read[14..18], &1i32.to_le_bytes());
        assert_eq!(same_day.daily_taken, 1); // read-only projection
        assert!(preview_panel(&next, reset - 1).is_err());
    }

    #[test]
    fn completed_days_cap_at_twenty_and_invalid_inputs_fail_closed() {
        let start = boundary() + 1;
        let mut old = preview_credit(&HoneyCounters::default(), start, start + STEP).unwrap();
        old.days = 20;
        let max = preview_credit(&old, start + STEP, start + FULL).unwrap();
        assert_eq!((max.elapsed, max.days), (FULL, 20));
        assert_eq!(max.period_taken, old.period_taken);
        assert!(preview_credit(&old, start + 1, start).is_err());
        assert!(preview_credit(&old, start, start + MAX_INTERVAL + 1).is_err());
        old.elapsed = FULL + 1;
        assert!(preview_panel(&old, start).is_err());
    }
}
