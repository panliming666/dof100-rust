//! A070 fixed fd72 detached broken-jar count rollover comparison.
//! Source JarProgress03.At observes a service day, preserving cumulative
//! counts and restarting daily/weekly counts only for forward transitions.
//! No date is obtained, fabricated or written; no claim or reward is compared.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedJarCounts {
    pub day: i32,
    pub today: i32,
    pub this_week: i32,
    pub fatigue_week: i32,
    pub fatigue: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JarCountComparison {
    UnknownObservation,
    Different,
    MatchesSourceCountComparison,
}

const SOURCE_MAX_SERVICE_DAY: i32 = 3_652_058; // DateOnly.MaxValue.DayNumber

fn ordinary_counts(value: ObservedJarCounts) -> bool {
    (0..=SOURCE_MAX_SERVICE_DAY).contains(&value.day)
        && (0..=3).contains(&value.today)
        && (0..=20).contains(&value.this_week)
        && (0..=500).contains(&value.fatigue_week)
        && (0..=1000).contains(&value.fatigue)
        && (0..=100).contains(&value.total)
}

/// Compare independently observed count snapshots around only At(service_day),
/// not subsequent Clear, Spend or Claim operations. Days are supplied as
/// existing observations; matching is no evidence of activity or entitlement.
/// Ordinary bounded counts only; this is not a malformed-record migration.
pub fn compare_observed_jar_count_rollover(
    before: Option<ObservedJarCounts>,
    observed_service_day: Option<i32>,
    after: Option<ObservedJarCounts>,
) -> JarCountComparison {
    use JarCountComparison::*;
    let (Some(before), Some(day), Some(after)) = (before, observed_service_day, after) else {
        return UnknownObservation;
    };
    if !(0..=SOURCE_MAX_SERVICE_DAY).contains(&day)
        || !ordinary_counts(before)
        || !ordinary_counts(after)
    {
        return UnknownObservation;
    }
    if day <= before.day {
        return if before == after {
            MatchesSourceCountComparison
        } else {
            Different
        };
    }
    // Original signed C# integer division truncates toward zero, as Rust
    // does. Nonnegative observed day values ensure subtraction is safe.
    let thursday = (before.day - 3) / 7 != (day - 3) / 7;
    let matches = after.day == day
        && after.today == 0
        && after.this_week == if thursday { 0 } else { before.this_week }
        && after.fatigue_week == if thursday { 0 } else { before.fatigue_week }
        && after.fatigue == before.fatigue
        && after.total == before.total;
    if matches {
        MatchesSourceCountComparison
    } else {
        Different
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use JarCountComparison::*;

    fn prior(day: i32) -> ObservedJarCounts {
        // Detached numerical test vectors, not a run or activity record.
        ObservedJarCounts {
            day,
            today: 2,
            this_week: 19,
            fatigue_week: 490,
            fatigue: 990,
            total: 98,
        }
    }

    #[test]
    fn observed_same_or_backward_day_preserves_all_counts() {
        let old = prior(10);
        for day in [0, 9, 10] {
            assert_eq!(
                compare_observed_jar_count_rollover(Some(old), Some(day), Some(old)),
                MatchesSourceCountComparison
            );
        }
        let wrong = ObservedJarCounts { today: 0, ..old };
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(10), Some(wrong)),
            Different
        );
    }

    #[test]
    fn forward_same_week_restarts_daily_but_thursday_restarts_weekly() {
        let old = prior(10);
        let next = ObservedJarCounts {
            day: 11,
            today: 0,
            ..old
        };
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(11), Some(next)),
            MatchesSourceCountComparison
        );
        let old = prior(9);
        let next = ObservedJarCounts {
            day: 10,
            today: 0,
            this_week: 0,
            fatigue_week: 0,
            ..old
        };
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(10), Some(next)),
            MatchesSourceCountComparison
        );
        for wrong in [
            ObservedJarCounts { today: 1, ..next },
            ObservedJarCounts {
                this_week: 19,
                ..next
            },
            ObservedJarCounts {
                fatigue_week: 490,
                ..next
            },
            ObservedJarCounts { fatigue: 0, ..next },
            ObservedJarCounts { total: 0, ..next },
            ObservedJarCounts { day: 9, ..next },
        ] {
            assert_eq!(
                compare_observed_jar_count_rollover(Some(old), Some(10), Some(wrong)),
                Different
            );
        }
        let next = ObservedJarCounts {
            day: SOURCE_MAX_SERVICE_DAY,
            ..next
        };
        assert_eq!(
            compare_observed_jar_count_rollover(
                Some(old),
                Some(SOURCE_MAX_SERVICE_DAY),
                Some(next)
            ),
            MatchesSourceCountComparison
        );
    }

    #[test]
    fn source_signed_early_day_index_and_unknown_observations() {
        let old = prior(0);
        let next = ObservedJarCounts {
            day: 1,
            today: 0,
            ..old
        };
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(1), Some(next)),
            MatchesSourceCountComparison
        );
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(-1), Some(next)),
            UnknownObservation
        );
        for (before, day, after) in [
            (old, SOURCE_MAX_SERVICE_DAY + 1, next),
            (
                ObservedJarCounts {
                    day: SOURCE_MAX_SERVICE_DAY + 1,
                    ..old
                },
                1,
                next,
            ),
            (
                old,
                1,
                ObservedJarCounts {
                    day: SOURCE_MAX_SERVICE_DAY + 1,
                    ..next
                },
            ),
        ] {
            assert_eq!(
                compare_observed_jar_count_rollover(Some(before), Some(day), Some(after)),
                UnknownObservation
            );
        }
        assert_eq!(
            compare_observed_jar_count_rollover(None, Some(1), Some(next)),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), None, Some(next)),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_jar_count_rollover(Some(old), Some(1), None),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_jar_count_rollover(
                Some(ObservedJarCounts {
                    fatigue_week: 501,
                    ..old
                }),
                Some(1),
                Some(next)
            ),
            UnknownObservation
        );
    }
}
