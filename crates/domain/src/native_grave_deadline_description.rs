//! Read-only Grave Tower deadline observation.
//! Fixed fd72 source GraveTowerCN.cs 662e13209d1c636e4c7a65c66fdcc62217b07fab
//! Run.Expired; GraveTowerCN.Pvf.cs a78649d7f853ca4009db31b87fb7142dba3d8982.
//! No clock read, deadline creation, floor advance, defeat, reward or run mutation.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GraveDeadlineDescription {
    NotCounting,
    WithinObservedDeadline,
    PastObservedDeadline,
}

/// Describe already-observed counters and monotonic clock values only.
/// No result is a current-run proof, timeout action, or entry permission.
pub fn describe_observed_grave_deadline(
    loaded: bool,
    observed_floor: u8,
    observed_cleared: u8,
    observed_deadline: i64,
    observed_tick: i64,
) -> Option<GraveDeadlineDescription> {
    if observed_floor > 100 || observed_cleared > observed_floor {
        return None;
    }
    if !loaded || observed_floor == observed_cleared {
        return Some(GraveDeadlineDescription::NotCounting);
    }
    // Original comparison is strictly greater, not greater-or-equal.
    Some(if observed_tick > observed_deadline {
        GraveDeadlineDescription::PastObservedDeadline
    } else {
        GraveDeadlineDescription::WithinObservedDeadline
    })
}

#[cfg(test)]
mod tests {
    use super::{GraveDeadlineDescription as View, describe_observed_grave_deadline as describe};

    #[test]
    fn observed_deadline_boundary_is_strictly_after() {
        assert_eq!(
            describe(true, 10, 9, 60_000, 59_999),
            Some(View::WithinObservedDeadline)
        );
        assert_eq!(
            describe(true, 10, 9, 60_000, 60_000),
            Some(View::WithinObservedDeadline)
        );
        assert_eq!(
            describe(true, 10, 9, 60_000, 60_001),
            Some(View::PastObservedDeadline)
        );
        assert_eq!(
            describe(true, 100, 99, i64::MAX, i64::MAX),
            Some(View::WithinObservedDeadline)
        );
    }

    #[test]
    fn inactive_or_completed_observations_do_not_count() {
        assert_eq!(describe(false, 1, 0, 0, 1), Some(View::NotCounting));
        assert_eq!(describe(true, 0, 0, 0, 1), Some(View::NotCounting));
        assert_eq!(
            describe(true, 100, 100, 60_000, 60_001),
            Some(View::NotCounting)
        );
        assert_eq!(describe(true, 101, 100, 0, 1), None);
        assert_eq!(describe(true, 9, 10, 0, 1), None);
    }
}
