//! Read-only original milestone interval labels; no reward values,
//! transaction, claim decision, entitlement, or persisted marker.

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
}
