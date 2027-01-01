//! Compare an independently observed Blood Altar best-time record.
//! Fixed fd72 BloodAltar.Rewards.cs c7cb783524f1e233d54eafafb496d8f98c8cdc9c
//! and BloodAltar.cs 33d3e36f5e7d4247c345986e4aa0f7abd10f3d87.
//! Does not create a completion, change a record, sample a clock or award.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedAltarBest {
    Unknown,
    Absent,
    Present(u32),
}

/// Compare existing before and after record observations against the
/// original minimum rule, with the independently observed run result.
/// A saved zero is distinct from absence. This cannot establish a result
/// or write a best time, and no prospective value is returned.
pub fn matches_observed_altar_best(
    before: ObservedAltarBest,
    after: ObservedAltarBest,
    observed_elapsed_ms: u32,
) -> Option<bool> {
    use ObservedAltarBest::*;
    if observed_elapsed_ms == 0 {
        return None;
    }
    let prior = match before {
        Unknown => return None,
        Absent => u32::MAX,
        Present(value) => value,
    };
    match after {
        Unknown => None,
        Absent => Some(false),
        Present(value) => Some(value == prior.min(observed_elapsed_ms)),
    }
}

#[cfg(test)]
mod tests {
    use super::{ObservedAltarBest as Best, matches_observed_altar_best as compare};

    #[test]
    fn source_observed_absence_and_existing_minimum_are_distinct() {
        for (before, elapsed, after) in [
            (Best::Absent, 500, Best::Present(500)),
            (Best::Present(800), 500, Best::Present(500)),
            (Best::Present(300), 500, Best::Present(300)),
            (Best::Present(500), 500, Best::Present(500)),
            (Best::Present(0), 500, Best::Present(0)),
            (Best::Absent, u32::MAX, Best::Present(u32::MAX)),
        ] {
            assert_eq!(compare(before, after, elapsed), Some(true));
        }
        assert_eq!(
            compare(Best::Present(0), Best::Present(500), 500),
            Some(false)
        );
        assert_eq!(
            compare(Best::Present(300), Best::Present(500), 500),
            Some(false)
        );
        assert_eq!(compare(Best::Absent, Best::Absent, 500), Some(false));
    }

    #[test]
    fn unobserved_records_or_non_result_elapsed_are_not_compared() {
        assert_eq!(compare(Best::Unknown, Best::Present(500), 500), None);
        assert_eq!(compare(Best::Absent, Best::Unknown, 500), None);
        assert_eq!(compare(Best::Absent, Best::Present(0), 0), None);
    }
}
