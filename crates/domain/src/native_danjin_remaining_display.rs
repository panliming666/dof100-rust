//! Fixed fd72 Danjin jar post-result remaining-count description.
//! GameServer.Danjin.cs uses distinct item labels, not weighted row count,
//! and excludes every row matching the already selected result.
//! No draw, probability, new result, stock update, eligibility or reward.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedJarStock {
    Unlimited,
    Limited,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JarRemainingDisplay {
    Unlimited,
    LimitedDistinct(u32),
}

/// The pool must have already been observed after all earlier committed
/// removals, and the supplied label must be the existing observed draw
/// result in that very pool. Neither is acquired or generated here.
/// This is a count of display labels only, not new stock or a draw plan.
pub fn describe_observed_remaining(
    stock: Option<ObservedJarStock>,
    observed_pool_labels: Option<&[u32]>,
    observed_selected_label: Option<u32>,
) -> Option<JarRemainingDisplay> {
    let (stock, labels, selected) = (stock?, observed_pool_labels?, observed_selected_label?);
    if selected == 0 || labels.contains(&0) || !labels.contains(&selected) {
        return None;
    }
    match stock {
        ObservedJarStock::Unlimited => Some(JarRemainingDisplay::Unlimited),
        ObservedJarStock::Limited => {
            let distinct = labels
                .iter()
                .copied()
                .filter(|&label| label != selected)
                .collect::<BTreeSet<_>>();
            Some(JarRemainingDisplay::LimitedDistinct(
                u32::try_from(distinct.len()).ok()?,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use JarRemainingDisplay::*;
    use ObservedJarStock as Stock;

    #[test]
    fn original_remaining_counts_distinct_labels_not_weighted_rows() {
        // Detached numeric labels only, not real items or a generated pick.
        let pool = [1, 1, 2, 3, 3, 4, 4, 4];
        for picked in [1, 2, 3, 4] {
            assert_eq!(
                describe_observed_remaining(Some(Stock::Limited), Some(&pool), Some(picked)),
                Some(LimitedDistinct(3))
            );
        }
        assert_eq!(
            describe_observed_remaining(Some(Stock::Limited), Some(&[5, 5, 5]), Some(5)),
            Some(LimitedDistinct(0))
        );
        assert_eq!(
            describe_observed_remaining(Some(Stock::Unlimited), Some(&pool), Some(1)),
            Some(Unlimited)
        );
    }

    #[test]
    fn unknown_empty_or_nonmatching_result_never_fabricates_a_count() {
        let limited = Some(Stock::Limited);
        assert!(describe_observed_remaining(None, Some(&[1]), Some(1)).is_none());
        assert!(describe_observed_remaining(limited, None, Some(1)).is_none());
        assert!(describe_observed_remaining(limited, Some(&[1]), None).is_none());
        assert!(describe_observed_remaining(limited, Some(&[]), Some(1)).is_none());
        assert!(describe_observed_remaining(limited, Some(&[1, 2]), Some(3)).is_none());
        assert!(describe_observed_remaining(limited, Some(&[0, 1]), Some(1)).is_none());
        assert!(describe_observed_remaining(Some(Stock::Unlimited), Some(&[1]), Some(2)).is_none());
    }
}
