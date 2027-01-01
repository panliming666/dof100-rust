//! Read-only Pixel town rest deadline marker from complete observed values.
//!
//! Fixed C# fd72 Activities03/GameServer.PixelView03.cs
//! (dfa0854365e2c78e86d8c7f703b321ddc0b8c78c), PublishPixel03Async.
//! The inputs are already observed projected hero RestUntil values, not
//! persisted pre-projection state. No clock, recovery, scheduling, or change
//! to any hero, qualification, or game state is performed.

/// Source wake starts at zero and retains the earliest positive projected
/// deadline. An unavailable observation is not a known empty projection.
pub fn observe_pixel_rest_deadline(complete_projected_deadlines: Option<&[i64]>) -> Option<i64> {
    let deadlines = complete_projected_deadlines?;
    Some(
        deadlines
            .iter()
            .copied()
            .filter(|&deadline| deadline > 0)
            .min()
            .unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_rest_marker_is_the_earliest_positive_deadline() {
        assert_eq!(
            observe_pixel_rest_deadline(Some(&[51, 0, 43, 51, -7])),
            Some(43)
        );
        assert_eq!(
            observe_pixel_rest_deadline(Some(&[43, -7, 51, 0, 51])),
            Some(43)
        );
        assert_eq!(
            observe_pixel_rest_deadline(Some(&[i64::MAX, 1, i64::MIN])),
            Some(1)
        );
        assert_eq!(
            observe_pixel_rest_deadline(Some(&[i64::MAX])),
            Some(i64::MAX)
        );
    }

    #[test]
    fn source_rest_marker_is_zero_without_a_positive_deadline() {
        assert_eq!(observe_pixel_rest_deadline(Some(&[])), Some(0));
        assert_eq!(
            observe_pixel_rest_deadline(Some(&[0, -1, i64::MIN])),
            Some(0)
        );
    }

    #[test]
    fn unavailable_projected_rest_observation_remains_unknown() {
        assert_eq!(observe_pixel_rest_deadline(None), None);
    }
}
