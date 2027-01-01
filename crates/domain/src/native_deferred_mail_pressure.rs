//! Source-specific deferred-mail pressure accounting, not an admission decision.
//!
//! Fixed C# fd72: GameServer.TournamentMail.cs (d0770d9a, L74) and
//! GameServer.ExileRetryMail.cs (32b9d7d6, L104). The caller must supply
//! already observed complete valid inbox counts after the original recipient
//! filtering. This is not the visible page, nor a universal mail capacity.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeferredMailPressure {
    pub observed_letters: usize,
    pub letter_threshold: bool,
    /// Not evaluated by the source when its letter threshold is reached.
    pub observed_slot_units: Option<i32>,
    pub slot_threshold: Option<bool>,
}

pub fn observe_deferred_mail_pressure(
    complete_unclaimed_counts: Option<&[i32]>,
) -> Option<DeferredMailPressure> {
    let counts = complete_unclaimed_counts?;
    if counts.iter().any(|&count| count < 0) {
        return None;
    }
    if counts.len() >= 100 {
        return Some(DeferredMailPressure {
            observed_letters: counts.len(),
            letter_threshold: true,
            observed_slot_units: None,
            slot_threshold: None,
        });
    }
    let units = counts
        .iter()
        .try_fold(0i32, |sum, &count| sum.checked_add(count.max(1)))?;
    Some(DeferredMailPressure {
        observed_letters: counts.len(),
        letter_threshold: false,
        observed_slot_units: Some(units),
        slot_threshold: Some(units >= 255),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_deferred_mail_letter_threshold_is_not_the_visible_page_limit() {
        for count in [0, 50, 51, 99] {
            let result = observe_deferred_mail_pressure(Some(&vec![0; count])).unwrap();
            assert_eq!(result.observed_letters, count);
            assert!(!result.letter_threshold);
            assert_eq!(result.observed_slot_units, Some(count as i32));
            assert_eq!(result.slot_threshold, Some(false));
        }
        let result = observe_deferred_mail_pressure(Some(&[i32::MAX; 100])).unwrap();
        assert!(result.letter_threshold);
        assert_eq!(result.observed_slot_units, None);
        assert_eq!(result.slot_threshold, None);
    }

    #[test]
    fn original_deferred_mail_slot_units_count_at_least_one_per_letter() {
        for (last, units, threshold) in [(252, 254, false), (253, 255, true), (254, 256, true)] {
            let result = observe_deferred_mail_pressure(Some(&[0, 1, last])).unwrap();
            assert_eq!(result.observed_slot_units, Some(units));
            assert_eq!(result.slot_threshold, Some(threshold));
            assert!(!result.letter_threshold);
        }
    }

    #[test]
    fn unknown_invalid_or_unrepresentable_complete_observations_stay_unknown() {
        assert_eq!(observe_deferred_mail_pressure(None), None);
        assert_eq!(observe_deferred_mail_pressure(Some(&[-1])), None);
        assert_eq!(observe_deferred_mail_pressure(Some(&[i32::MAX, 0])), None);
    }
}
