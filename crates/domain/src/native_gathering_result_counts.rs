//! Read-only Gathering result counts, fixed source fd72e699.
//! AdventureChallenges.Gathering.cs 1c46884637b6b27c4cef5e16315ca429db0a94ac,
//! GatheringCount/GatheringUsed; GameServer.Gathering.cs 9ea32e67fbaf213d52a54702eab42901f0b87821.
//! Input counts describe already observed daily distinct rosters, not new teams or wins.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GatheringResultCounts {
    pub entry_day_count: i32,
    pub entry_week_count: i32,
}

fn tournament_week(day: i32) -> i32 {
    // Source DateOnly.DayNumber, Thursday service-week boundary.
    (day - 3) / 7
}

/// Describe the source result notice's existing count fields only.
/// The caller has already established the real observed entry service day.
/// This does not test eligibility, increment any count, or calculate rewards.
pub fn observed_gathering_counts(
    entry_day: i32,
    observed_distinct_daily_counts: &BTreeMap<i32, usize>,
) -> Option<GatheringResultCounts> {
    let valid_day = |day| (1..=3_652_058).contains(&day);
    if !valid_day(entry_day)
        || observed_distinct_daily_counts
            .keys()
            .any(|&day| !valid_day(day))
    {
        return None;
    }
    let entry_week = tournament_week(entry_day);
    let entry_day_count = i32::try_from(
        observed_distinct_daily_counts
            .get(&entry_day)
            .copied()
            .unwrap_or(0),
    )
    .ok()?;
    let mut entry_week_count = 0i32;
    for (&day, &count) in observed_distinct_daily_counts {
        if tournament_week(day) == entry_week {
            entry_week_count = entry_week_count.checked_add(i32::try_from(count).ok()?)?;
        }
    }
    Some(GatheringResultCounts {
        entry_day_count,
        entry_week_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_counts_use_entry_week_not_later_observed_weeks() {
        // Scalar day-number/count arithmetic; no participant or completed run.
        let counts = BTreeMap::from([(9, 1), (10, 1), (11, 2), (17, 2)]);
        assert_eq!(
            observed_gathering_counts(11, &counts),
            Some(GatheringResultCounts {
                entry_day_count: 2,
                entry_week_count: 3,
            })
        );
        assert_eq!(
            observed_gathering_counts(9, &counts),
            Some(GatheringResultCounts {
                entry_day_count: 1,
                entry_week_count: 1,
            })
        );
        assert_eq!(
            observed_gathering_counts(17, &counts),
            Some(GatheringResultCounts {
                entry_day_count: 2,
                entry_week_count: 2,
            })
        );
        assert_eq!(
            observed_gathering_counts(12, &counts),
            Some(GatheringResultCounts {
                entry_day_count: 0,
                entry_week_count: 3,
            })
        );
    }

    #[test]
    fn original_dateonly_upper_bound_is_not_an_observed_service_day() {
        let empty = BTreeMap::new();
        assert_eq!(
            observed_gathering_counts(3_652_058, &empty),
            Some(GatheringResultCounts {
                entry_day_count: 0,
                entry_week_count: 0,
            })
        );
        assert_eq!(observed_gathering_counts(3_652_059, &empty), None);
        assert_eq!(
            observed_gathering_counts(3_652_058, &BTreeMap::from([(3_652_059, 1)])),
            None
        );
        assert_eq!(observed_gathering_counts(i32::MAX, &empty), None);
    }

    #[test]
    fn observed_counts_keep_empty_and_reject_invalid_arithmetic() {
        let empty = BTreeMap::new();
        assert_eq!(
            observed_gathering_counts(10, &empty),
            Some(GatheringResultCounts {
                entry_day_count: 0,
                entry_week_count: 0,
            })
        );
        assert_eq!(observed_gathering_counts(0, &empty), None);
        assert_eq!(
            observed_gathering_counts(10, &BTreeMap::from([(i32::MIN, 1)])),
            None
        );
        let overflow = BTreeMap::from([(10, i32::MAX as usize), (11, 1)]);
        assert_eq!(observed_gathering_counts(10, &overflow), None);
    }
}
