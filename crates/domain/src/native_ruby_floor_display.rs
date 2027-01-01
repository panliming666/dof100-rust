//! Read-only regular Ruby tower progress display, fixed source fd72.
//! CharStore.Ruby03.cs 66d2a97e7569d171935087f48ffca6cb56f8c7be
//! RubyCleared03 and GameServer.RubyWindow.cs 83bb5b1223f162242d24621dfd5114d075e4de89.
//! No stored counter, calendar, run, route, eligibility, or reward is produced.

/// Project the existing weekly regular-floor count for the source panel.
/// Missing historical week/count are observed absence, not new state.
pub fn observed_weekly_cleared(
    saved_week: Option<&str>,
    saved_cleared: Option<i32>,
    observed_week: &str,
) -> Option<u8> {
    let count = match saved_week {
        Some(week) if week == observed_week => saved_cleared.unwrap_or(0),
        Some(week)
            if week
                .encode_utf16()
                .cmp(observed_week.encode_utf16())
                .is_gt() =>
        {
            return None;
        }
        _ => 0,
    };
    (0..=60).contains(&count).then_some(count as u8)
}

/// Existing active ordinary floor's displayed previous completion count.
/// The floor is an observation; this does not select or complete another floor.
pub fn observed_regular_floor_display(floor: i32) -> Option<u8> {
    if !(1..=60).contains(&floor) {
        return None;
    }
    Some((floor - 1) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_weekly_cleared_keeps_source_range_and_absence() {
        let current = "2026-12-31";
        let previous = "2026-12-24";
        let future = "2027-01-07";
        assert_eq!(observed_weekly_cleared(None, None, current), Some(0));
        assert_eq!(
            observed_weekly_cleared(Some(current), None, current),
            Some(0)
        );
        for count in 0..=60 {
            assert_eq!(
                observed_weekly_cleared(Some(current), Some(count), current),
                Some(count as u8)
            );
        }
        for count in [-1, 61, i32::MIN, i32::MAX] {
            assert_eq!(
                observed_weekly_cleared(Some(current), Some(count), current),
                None
            );
        }
        assert_eq!(
            observed_weekly_cleared(Some(previous), Some(60), current),
            Some(0)
        );
        assert_eq!(
            observed_weekly_cleared(Some(future), Some(1), current),
            None
        );
    }

    #[test]
    fn observed_regular_floor_display_has_exact_previous_count() {
        for floor in 1..=60 {
            assert_eq!(
                observed_regular_floor_display(floor),
                Some((floor - 1) as u8)
            );
        }
        for floor in [i32::MIN, 0, 61, i32::MAX] {
            assert_eq!(observed_regular_floor_display(floor), None);
        }
    }

    #[test]
    fn old_week_count_is_ignored_but_same_or_future_week_is_not() {
        // Fixed source RubyCleared03 chooses the current-week object before
        // reading its count; a past object's invalid numeric count is not read.
        let current = "2026-12-31";
        let previous = "2026-12-24";
        let future = "2027-01-07";
        for count in [None, Some(i32::MIN), Some(-1), Some(61), Some(i32::MAX)] {
            assert_eq!(observed_weekly_cleared(None, count, current), Some(0));
            assert_eq!(
                observed_weekly_cleared(Some(previous), count, current),
                Some(0)
            );
            assert_eq!(observed_weekly_cleared(Some(future), count, current), None);
        }
        assert_eq!(
            observed_weekly_cleared(Some(current), None, current),
            Some(0)
        );
        for invalid in [i32::MIN, -1, 61, i32::MAX] {
            assert_eq!(
                observed_weekly_cleared(Some(current), Some(invalid), current),
                None
            );
        }
    }
}
