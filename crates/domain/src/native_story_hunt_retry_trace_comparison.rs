//! Fixed fd72 detached F162 retry-trace comparison only.
//! LevelStory.HuntResume.cs visits distinct initial accepted parents in
//! their original order. Each real result commits before the next visit;
//! a failed finish stops iteration. This helper never produces a retry
//! instruction, receipt, task fact, result row or reward.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedVisitResult {
    Skipped,
    OriginallyCommitted,
    FinishFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedVisit {
    pub parent: u32,
    pub result: ObservedVisitResult,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryTraceComparison {
    UnknownObservation,
    Different,
    MatchesSourceOrdering {
        observed_commits: usize,
        stopped_on_observed_failure: bool,
    },
}

/// Compare a complete independently observed trace. The supplied commit
/// labels are observations, not generated assertions of successful writes.
/// This only checks source iteration ordering and stop/prefix semantics.
pub fn compare_observed_retry_trace(
    original_accepted: Option<&[u32]>,
    observed_visits: Option<&[ObservedVisit]>,
) -> RetryTraceComparison {
    use ObservedVisitResult::*;
    use RetryTraceComparison::*;
    let (Some(accepted), Some(visits)) = (original_accepted, observed_visits) else {
        return UnknownObservation;
    };
    if accepted.contains(&0) || visits.iter().any(|v| v.parent == 0) {
        return UnknownObservation;
    }
    let mut seen = BTreeSet::new();
    let mut original_order = accepted.iter().copied().filter(|id| seen.insert(*id));
    let mut observed_commits = 0;
    for (i, visit) in visits.iter().enumerate() {
        if original_order.next() != Some(visit.parent) {
            return Different;
        }
        // The source's three fixed resume parents only; this is not a
        // prediction that any of these has earned a pending reward.
        if visit.result != Skipped && !matches!(visit.parent, 3458 | 3640 | 3748) {
            return Different;
        }
        match visit.result {
            Skipped => {}
            OriginallyCommitted => observed_commits += 1,
            FinishFailed => {
                return if i + 1 == visits.len() {
                    MatchesSourceOrdering {
                        observed_commits,
                        stopped_on_observed_failure: true,
                    }
                } else {
                    Different
                };
            }
        }
    }
    if original_order.next().is_some() {
        return Different;
    }
    MatchesSourceOrdering {
        observed_commits,
        stopped_on_observed_failure: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedVisitResult::*;
    use RetryTraceComparison::*;

    fn visit(parent: u32, result: ObservedVisitResult) -> ObservedVisit {
        ObservedVisit { parent, result }
    }

    #[test]
    fn original_distinct_parent_order_and_committed_prefix_stop() {
        let accepted = [5, 3458, 5, 3640, 3748, 3458];
        let prefix = [
            visit(5, Skipped),
            visit(3458, OriginallyCommitted),
            visit(3640, FinishFailed),
        ];
        assert_eq!(
            compare_observed_retry_trace(Some(&accepted), Some(&prefix)),
            MatchesSourceOrdering {
                observed_commits: 1,
                stopped_on_observed_failure: true
            }
        );
        let full = [
            visit(5, Skipped),
            visit(3458, OriginallyCommitted),
            visit(3640, Skipped),
            visit(3748, OriginallyCommitted),
        ];
        assert_eq!(
            compare_observed_retry_trace(Some(&accepted), Some(&full)),
            MatchesSourceOrdering {
                observed_commits: 2,
                stopped_on_observed_failure: false
            }
        );
        assert_eq!(
            compare_observed_retry_trace(Some(&accepted), Some(&full[..3])),
            Different
        );
        let after_failure = [
            prefix[0],
            prefix[1],
            prefix[2],
            visit(3748, OriginallyCommitted),
        ];
        assert_eq!(
            compare_observed_retry_trace(Some(&accepted), Some(&after_failure)),
            Different
        );
    }

    #[test]
    fn observed_empty_and_skip_only_complete_without_commits() {
        for (accepted, visits) in [
            (&[][..], &[][..]),
            (&[10, 10][..], &[visit(10, Skipped)][..]),
        ] {
            assert_eq!(
                compare_observed_retry_trace(Some(accepted), Some(visits)),
                MatchesSourceOrdering {
                    observed_commits: 0,
                    stopped_on_observed_failure: false
                }
            );
        }
        assert_eq!(
            compare_observed_retry_trace(Some(&[3458]), Some(&[visit(3458, FinishFailed)])),
            MatchesSourceOrdering {
                observed_commits: 0,
                stopped_on_observed_failure: true
            }
        );
    }

    #[test]
    fn unknown_misordered_duplicate_or_unrelated_commit_is_not_a_match() {
        assert_eq!(
            compare_observed_retry_trace(None, Some(&[])),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_retry_trace(Some(&[]), None),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_retry_trace(Some(&[0]), Some(&[])),
            UnknownObservation
        );
        let accepted = [3458, 3640, 3458];
        for wrong in [
            &[visit(3640, Skipped), visit(3458, Skipped)][..],
            &[visit(3458, Skipped), visit(3458, OriginallyCommitted)][..],
            &[visit(3458, Skipped), visit(9999, FinishFailed)][..],
        ] {
            assert_eq!(
                compare_observed_retry_trace(Some(&accepted), Some(wrong)),
                Different
            );
        }
        assert_eq!(
            compare_observed_retry_trace(Some(&[10]), Some(&[visit(10, OriginallyCommitted)])),
            Different
        );
        assert_eq!(
            compare_observed_retry_trace(Some(&[10]), Some(&[visit(10, FinishFailed)])),
            Different
        );
    }
}
