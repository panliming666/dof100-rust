//! Read-only original milestone interval labels and capacity comparison;
//! no transaction, claim decision, entitlement, or persisted marker.

/// Milestone level column of the original pinned AradRoster.Rewards table.
pub const SOURCE_MILESTONE_LABELS: [i32; 5] = [10, 20, 30, 40, 50];

/// For already observed unit grade, level and saved historical marker only.
/// Unknown grade/level yields None. A signed old marker is compared as stored:
/// this does not normalize it or establish that even one milestone is payable.
pub fn observe_milestone_interval(grade: i32, level: i32, stored_marker: i32) -> Option<Vec<i32>> {
    if !(1..=5).contains(&grade) || !(1..=50).contains(&level) {
        return None;
    }
    Some(
        SOURCE_MILESTONE_LABELS
            .into_iter()
            .filter(|label| *label > stored_marker && *label <= level)
            .collect(),
    )
}

/// Describe only the initial consecutive milestone labels whose already
/// observed reward descriptions fit the stated space. Callers supply the
/// existing source descriptions for the interval, not new reward values
/// inferred by this function. No wallet, earned fact, or marker is updated.
/// A later cheaper description never skips an earlier non-fitting one.
pub fn observed_milestone_capacity_prefix(
    interval: &[i32],
    descriptions: &[(i32, i32)],
    space: i32,
) -> Option<Vec<i32>> {
    if interval.len() != descriptions.len()
        || !SOURCE_MILESTONE_LABELS
            .windows(interval.len().max(1))
            .any(|part| interval.is_empty() || part == interval)
        || interval
            .iter()
            .zip(descriptions)
            .any(|(&label, &(described_label, amount))| label != described_label || amount <= 0)
    {
        return None;
    }
    let mut remaining = space;
    let mut labels = Vec::new();
    for &(label, amount) in descriptions {
        if amount > remaining {
            break;
        }
        remaining -= amount;
        labels.push(label);
    }
    Some(labels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_milestone_interval_edges() {
        assert_eq!(observe_milestone_interval(5, 9, 0), Some(vec![]));
        assert_eq!(observe_milestone_interval(5, 10, 0), Some(vec![10]));
        assert_eq!(observe_milestone_interval(5, 10, 10), Some(vec![]));
        assert_eq!(
            observe_milestone_interval(1, 40, 19),
            Some(vec![20, 30, 40])
        );
        assert_eq!(observe_milestone_interval(3, 20, 30), Some(vec![]));
        assert_eq!(
            observe_milestone_interval(2, 50, -1),
            Some(vec![10, 20, 30, 40, 50])
        );
        assert_eq!(observe_milestone_interval(6, 50, 0), None);
        assert_eq!(observe_milestone_interval(5, 51, 0), None);
    }

    #[test]
    fn source_capacity_keeps_only_the_initial_fitting_prefix() {
        let interval = observe_milestone_interval(5, 50, 10).unwrap();
        let descriptions = [(20, 200), (30, 200), (40, 200), (50, 200)];
        for (space, expected) in [
            (-1, vec![]),
            (0, vec![]),
            (199, vec![]),
            (200, vec![20]),
            (399, vec![20]),
            (400, vec![20, 30]),
            (799, vec![20, 30, 40]),
            (800, vec![20, 30, 40, 50]),
            (i32::MAX, vec![20, 30, 40, 50]),
        ] {
            assert_eq!(
                observed_milestone_capacity_prefix(&interval, &descriptions, space),
                Some(expected)
            );
        }
    }

    #[test]
    fn capacity_comparison_rejects_mismatches_and_cannot_overflow() {
        assert_eq!(
            observed_milestone_capacity_prefix(&[], &[], 0),
            Some(vec![])
        );
        assert_eq!(
            observed_milestone_capacity_prefix(&[10, 20], &[(10, i32::MAX), (20, 1)], i32::MAX),
            Some(vec![10])
        );
        assert_eq!(
            observed_milestone_capacity_prefix(&[10, 20], &[(10, 2), (20, 1)], 1),
            Some(vec![])
        );
        assert_eq!(
            observed_milestone_capacity_prefix(&[10, 30], &[(10, 50), (30, 50)], 100),
            None
        );
        assert_eq!(
            observed_milestone_capacity_prefix(&[10], &[(20, 50)], 100),
            None
        );
        assert_eq!(
            observed_milestone_capacity_prefix(&[10], &[(10, 0)], 100),
            None
        );
        assert_eq!(observed_milestone_capacity_prefix(&[10], &[], 100), None);
    }
}
