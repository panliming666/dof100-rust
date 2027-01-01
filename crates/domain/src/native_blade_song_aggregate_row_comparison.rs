//! A023 fixed fd72 detached aggregation-row observation comparison.
//! GameServer.BladeSong.cs RefreshBladeSongProgress preserves claimed rows,
//! normally only raises observed aggregation progress, and corrects row 16
//! downwards if necessary. No child objective, reward or member is evaluated.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAggregateRow {
    pub progress: i32,
    pub claimed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AggregateRowComparison {
    UnknownObservation,
    Different,
    MatchesSourceComparison,
}

/// Compare independently observed fields only, from the aggregation pass,
/// not from the preceding cycle-reset pass. The derived count must itself
/// have been independently observed; this function never computes it from
/// objective data, determines eligibility or emits updated state.
pub fn compare_observed_aggregate_row(
    row_id: u32,
    derived_count: Option<i32>,
    before: Option<ObservedAggregateRow>,
    after: Option<ObservedAggregateRow>,
) -> AggregateRowComparison {
    use AggregateRowComparison::*;
    let maximum = match row_id {
        6 | 11 => 4,
        16 => 1,
        _ => return UnknownObservation,
    };
    let (Some(before), Some(after)) = (before, after) else {
        return UnknownObservation;
    };
    if before.progress < 0 || after.progress < 0 {
        return UnknownObservation;
    }
    if before.claimed {
        // Fixed source skips claimed aggregation rows, so an absent derived
        // observation is expected, not an invented count.
        if derived_count.is_some() {
            return UnknownObservation;
        }
        return if before == after {
            MatchesSourceComparison
        } else {
            Different
        };
    }
    let Some(derived) = derived_count.filter(|v| (0..=maximum).contains(v)) else {
        return UnknownObservation;
    };
    let matches = !after.claimed
        && if row_id == 16 {
            after.progress == derived
        } else {
            after.progress == before.progress.max(derived)
        };
    if matches {
        MatchesSourceComparison
    } else {
        Different
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AggregateRowComparison::*;

    fn row(progress: i32, claimed: bool) -> ObservedAggregateRow {
        ObservedAggregateRow { progress, claimed }
    }

    #[test]
    fn detached_original_aggregate_counts_only_rise_except_old_row16() {
        for id in [6, 11] {
            for (before, derived, after) in [(1, 4, 4), (4, 3, 4), (2, 0, 2), (4, 4, 4)] {
                assert_eq!(
                    compare_observed_aggregate_row(
                        id,
                        Some(derived),
                        Some(row(before, false)),
                        Some(row(after, false))
                    ),
                    MatchesSourceComparison
                );
            }
            assert_eq!(
                compare_observed_aggregate_row(
                    id,
                    Some(1),
                    Some(row(4, false)),
                    Some(row(1, false))
                ),
                Different
            );
        }
        assert_eq!(
            compare_observed_aggregate_row(16, Some(0), Some(row(1, false)), Some(row(0, false))),
            MatchesSourceComparison
        );
        assert_eq!(
            compare_observed_aggregate_row(16, Some(0), Some(row(1, false)), Some(row(1, false))),
            Different
        );
        assert_eq!(
            compare_observed_aggregate_row(16, Some(1), Some(row(0, false)), Some(row(1, false))),
            MatchesSourceComparison
        );
        assert_eq!(
            compare_observed_aggregate_row(
                16,
                Some(1),
                Some(row(i32::MAX, false)),
                Some(row(1, false))
            ),
            MatchesSourceComparison
        );
    }

    #[test]
    fn observed_claimed_row_is_skipped_and_never_reclassified() {
        for id in [6, 11, 16] {
            assert_eq!(
                compare_observed_aggregate_row(id, None, Some(row(4, true)), Some(row(4, true))),
                MatchesSourceComparison
            );
            assert_eq!(
                compare_observed_aggregate_row(id, None, Some(row(4, true)), Some(row(0, true))),
                Different
            );
            assert_eq!(
                compare_observed_aggregate_row(id, None, Some(row(4, true)), Some(row(4, false))),
                Different
            );
            assert_eq!(
                compare_observed_aggregate_row(id, Some(1), Some(row(4, true)), Some(row(4, true))),
                UnknownObservation
            );
        }
        assert_eq!(
            compare_observed_aggregate_row(16, Some(1), Some(row(0, false)), Some(row(1, true))),
            Different
        );
    }

    #[test]
    fn unknown_rows_and_unobserved_or_invalid_counts_fail_closed() {
        let empty = Some(row(0, false));
        for (id, derived) in [
            (0, Some(0)),
            (17, Some(0)),
            (6, Some(5)),
            (11, Some(-1)),
            (16, Some(2)),
            (16, None),
        ] {
            assert_eq!(
                compare_observed_aggregate_row(id, derived, empty, empty),
                UnknownObservation
            );
        }
        assert_eq!(
            compare_observed_aggregate_row(6, Some(0), None, empty),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_aggregate_row(6, Some(0), empty, None),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_aggregate_row(6, Some(0), Some(row(-1, false)), empty),
            UnknownObservation
        );
    }
}
