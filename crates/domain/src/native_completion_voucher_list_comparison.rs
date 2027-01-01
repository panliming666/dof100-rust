//! F167 fixed fd72 comparison of already observed completion-voucher lists.
//! The five source-defined ordinary Cloud Rising objective IDs are confined
//! to this detached comparison. No task state builder, completion receipt,
//! eligibility, item, reward, token, persistence or runtime caller.

use std::collections::BTreeSet;

const SOURCE_OBJECTIVES: [u32; 5] = [2670, 2671, 2672, 2673, 2674];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedVoucherListComparison {
    UnknownObservation,
    Different,
    MatchesSourceArithmetic { newly_completed: usize },
    TerminalObjectiveObservedListsUnchanged,
}

/// Compare two already observed detached list pairs. The comparison
/// is not proof that an operation was accepted, earned or authorized.
/// The expected sequence and count are never exposed as writable state.
pub fn compare_observed_voucher_lists(
    before_completed: Option<&[u32]>,
    before_accepted: Option<&[u32]>,
    after_completed: Option<&[u32]>,
    after_accepted: Option<&[u32]>,
) -> ObservedVoucherListComparison {
    use ObservedVoucherListComparison::*;
    let (
        Some(before_completed),
        Some(before_accepted),
        Some(after_completed),
        Some(after_accepted),
    ) = (
        before_completed,
        before_accepted,
        after_completed,
        after_accepted,
    )
    else {
        return UnknownObservation;
    };
    // Original list readers keep numeric UInt32 zero. Preserve it only
    // as an already observed anomalous list element, never as an objective.

    // The source does not repeat an already completed terminal objective.
    // Only compare the observed unchanged lists in that case.
    if before_completed.contains(&SOURCE_OBJECTIVES[4]) {
        return if before_completed == after_completed && before_accepted == after_accepted {
            TerminalObjectiveObservedListsUnchanged
        } else {
            Different
        };
    }

    // LINQ Concat(...).Distinct() retains first occurrence in input order;
    // Except(complete) similarly retains first distinct accepted occurrence.
    let old: BTreeSet<_> = before_completed.iter().copied().collect();
    let mut complete_seen = BTreeSet::new();
    let complete: Vec<_> = before_completed
        .iter()
        .chain(&SOURCE_OBJECTIVES)
        .copied()
        .filter(|id| complete_seen.insert(*id))
        .collect();
    let mut accepted_seen = BTreeSet::new();
    let accepted: Vec<_> = before_accepted
        .iter()
        .copied()
        .filter(|id| !complete_seen.contains(id) && accepted_seen.insert(*id))
        .collect();
    if complete != after_completed || accepted != after_accepted {
        return Different;
    }
    let newly_completed = complete.iter().filter(|id| !old.contains(id)).count();
    MatchesSourceArithmetic { newly_completed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedVoucherListComparison::*;

    #[test]
    fn fixed_source_five_list_items_and_newly_distinct_count() {
        // All lists here are detached mathematical fixtures, not role facts.
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&[]),
                Some(&[]),
                Some(&[2670, 2671, 2672, 2673, 2674]),
                Some(&[])
            ),
            MatchesSourceArithmetic { newly_completed: 5 }
        );
        let prior_complete = [42, 2671, 42, 2670];
        let prior_accepted = [99, 2672, 98, 99, 42, 2670];
        let final_complete = [42, 2671, 2670, 2672, 2673, 2674];
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&prior_complete),
                Some(&prior_accepted),
                Some(&final_complete),
                Some(&[99, 98])
            ),
            MatchesSourceArithmetic { newly_completed: 3 }
        );
        for wrong_complete in [
            &[42, 2670, 2671, 2672, 2673, 2674][..],
            &[2671, 2670, 2672, 2673, 2674][..],
            &[42, 2671, 2670, 2672, 2673, 2674, 2674][..],
        ] {
            assert_eq!(
                compare_observed_voucher_lists(
                    Some(&prior_complete),
                    Some(&prior_accepted),
                    Some(wrong_complete),
                    Some(&[99, 98])
                ),
                Different
            );
        }
        for wrong_accepted in [
            &[98, 99][..],
            &[99][..],
            &[99, 98, 2672][..],
            &[99, 98, 99][..],
        ] {
            assert_eq!(
                compare_observed_voucher_lists(
                    Some(&prior_complete),
                    Some(&prior_accepted),
                    Some(&final_complete),
                    Some(wrong_accepted)
                ),
                Different
            );
        }
    }

    #[test]
    fn observed_terminal_is_unchanged_not_a_new_completion() {
        let prior = [42, 2674];
        assert_eq!(
            compare_observed_voucher_lists(Some(&prior), Some(&[99]), Some(&prior), Some(&[99])),
            TerminalObjectiveObservedListsUnchanged
        );
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&prior),
                Some(&[99]),
                Some(&[42, 2674, 2670, 2671, 2672, 2673]),
                Some(&[99])
            ),
            Different
        );
        assert_eq!(
            compare_observed_voucher_lists(Some(&prior), Some(&[99]), Some(&prior), Some(&[])),
            Different
        );
    }

    #[test]
    fn missing_observations_do_not_match() {
        assert_eq!(
            compare_observed_voucher_lists(None, Some(&[]), Some(&[]), Some(&[])),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_voucher_lists(Some(&[]), None, Some(&[]), Some(&[])),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_voucher_lists(Some(&[]), Some(&[]), None, Some(&[])),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_voucher_lists(Some(&[]), Some(&[]), Some(&[]), None),
            UnknownObservation
        );
    }

    #[test]
    fn source_numeric_zero_is_preserved_only_as_an_observed_list_value() {
        let complete = [42, 0, 2670, 2671, 2672, 2673, 2674];
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&[42, 0, 42, 0]),
                Some(&[0, 99, 0, 98, 2670]),
                Some(&complete),
                Some(&[99, 98]),
            ),
            MatchesSourceArithmetic { newly_completed: 5 }
        );
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&[]),
                Some(&[0, 0, 99, 2670]),
                Some(&[2670, 2671, 2672, 2673, 2674]),
                Some(&[0, 99]),
            ),
            MatchesSourceArithmetic { newly_completed: 5 }
        );
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&[42, 0]),
                Some(&[]),
                Some(&[42, 2670, 2671, 2672, 2673, 2674]),
                Some(&[]),
            ),
            Different
        );
        assert_eq!(
            compare_observed_voucher_lists(
                Some(&[0, 2674]),
                Some(&[0]),
                Some(&[0, 2674]),
                Some(&[0]),
            ),
            TerminalObjectiveObservedListsUnchanged
        );
    }
}
