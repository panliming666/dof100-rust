//! Fixed-source arithmetic comparison of independently observed jar
//! fatigue numbers. FD72 source:
//! Activities03/GameServer.BrokenJar.cs abebb70da08c9eb0524ee1c161fce3caace06059
//! JarProgress03.Spend, and GameServer.MayProgress.cs
//! 0d647e097fc82d80938a349659112fe85f985b71 (positive used branch).
//! No event, date, fatigue consumption, counter update or reward is produced.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedJarFatiguePair {
    pub weekly: i32,
    pub total: i32,
}

/// Compare independently observed values around the source Spend branch,
/// after any separately observed period projection (which is not modeled
/// here). A match is not evidence of a real spend or a task fact.
/// Missing inputs and unsupported non-normal prior values remain unknown.
pub fn matches_observed_jar_fatigue_pair(
    before: Option<ObservedJarFatiguePair>,
    after: Option<ObservedJarFatiguePair>,
    observed_used: Option<i32>,
) -> Option<bool> {
    let (before, after, used) = (before?, after?, observed_used?);
    if !(0..=500).contains(&before.weekly) || !(0..=1_000).contains(&before.total) || used <= 0 {
        return None;
    }
    let amount = used.min((500 - before.weekly).min(1_000 - before.total));
    Some(after.weekly == before.weekly + amount && after.total == before.total + amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(weekly: i32, total: i32) -> Option<ObservedJarFatiguePair> {
        Some(ObservedJarFatiguePair { weekly, total })
    }

    #[test]
    fn original_two_caps_and_positive_no_change_cases() {
        for (before, used, after) in [
            (pair(1, 2), 4, pair(5, 6)),
            (pair(499, 700), 8, pair(500, 701)),
            (pair(100, 999), 8, pair(101, 1_000)),
            (pair(499, 999), 8, pair(500, 1_000)),
            (pair(500, 700), 1, pair(500, 700)),
            (pair(100, 1_000), 1, pair(100, 1_000)),
            (pair(500, 1_000), i32::MAX, pair(500, 1_000)),
            (pair(0, 0), i32::MAX, pair(500, 500)),
        ] {
            assert_eq!(
                matches_observed_jar_fatigue_pair(before, after, Some(used)),
                Some(true)
            );
        }
        assert_eq!(
            matches_observed_jar_fatigue_pair(pair(499, 700), pair(500, 708), Some(8)),
            Some(false)
        );
        assert_eq!(
            matches_observed_jar_fatigue_pair(pair(100, 999), pair(108, 1_000), Some(8)),
            Some(false)
        );
        assert_eq!(
            matches_observed_jar_fatigue_pair(pair(499, 999), pair(499, 999), Some(8)),
            Some(false)
        );
    }

    #[test]
    fn unknown_or_outside_normal_source_observations_remain_unknown() {
        let known = pair(10, 20);
        for before in [
            None,
            pair(-1, 20),
            pair(501, 20),
            pair(10, -1),
            pair(10, 1_001),
        ] {
            assert_eq!(
                matches_observed_jar_fatigue_pair(before, known, Some(1)),
                None
            );
        }
        for used in [None, Some(0), Some(-1)] {
            assert_eq!(matches_observed_jar_fatigue_pair(known, known, used), None);
        }
        assert_eq!(
            matches_observed_jar_fatigue_pair(known, None, Some(1)),
            None
        );
    }
}
