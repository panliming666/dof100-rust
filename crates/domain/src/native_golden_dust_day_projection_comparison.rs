//! Fixed-source comparison of independently observed Golden Dust day
//! projections only. FD72 GameServer.GoldenDust.cs
//! f2e8a95c2b83b72f7b23d51dd82868c2ed08c115,
//! GoldDustProgress.At and PublishDustAsync read projection.
//! No date, new book, prayer, drop, reward or state is produced.

/// Existing observed values. The found and shop rows remain opaque to
/// this comparison; their values and observation ordering are retained.
#[derive(Debug, PartialEq, Eq)]
pub struct ObservedDustDayProjection<'a, F, S> {
    pub day: i32,
    pub prayers: i32,
    pub found: &'a [F],
    pub shop: &'a [S],
}

/// Compare before/after values of the source read projection; never
/// return a projected book or treat the comparison as an event or grant.
/// The current service day has to be independently observed, not derived.
pub fn matches_observed_dust_day_projection<F: Eq, S: Eq>(
    before: Option<&ObservedDustDayProjection<'_, F, S>>,
    after: Option<&ObservedDustDayProjection<'_, F, S>>,
    observed_current_day: Option<i32>,
) -> Option<bool> {
    let (before, after) = (before?, after?);
    let day = observed_current_day.filter(|&day| day > 0)?;
    if before.prayers != after.prayers || before.shop != after.shop {
        return Some(false);
    }
    if day > before.day {
        Some(after.day == day && after.found.is_empty())
    } else {
        Some(after.day == before.day && after.found == before.found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Opaque synthetic labels only; not actual found actors or shop rows.
    fn observation<'a>(
        day: i32,
        prayers: i32,
        found: &'a [char],
        shop: &'a [char],
    ) -> ObservedDustDayProjection<'a, char, char> {
        ObservedDustDayProjection {
            day,
            prayers,
            found,
            shop,
        }
    }

    #[test]
    fn forward_observed_day_changes_only_day_and_found() {
        let before = observation(10, i32::MIN, &['a', 'b'], &['x', 'y']);
        let after = observation(11, i32::MIN, &[], &['x', 'y']);
        assert_eq!(
            matches_observed_dust_day_projection(Some(&before), Some(&after), Some(11)),
            Some(true)
        );
        for bad_after in [
            observation(12, i32::MIN, &[], &['x', 'y']),
            observation(11, 0, &[], &['x', 'y']),
            observation(11, i32::MIN, &['a'], &['x', 'y']),
            observation(11, i32::MIN, &[], &['y', 'x']),
            observation(11, i32::MIN, &[], &['x']),
        ] {
            assert_eq!(
                matches_observed_dust_day_projection(Some(&before), Some(&bad_after), Some(11)),
                Some(false)
            );
        }
    }

    #[test]
    fn same_or_future_observed_book_is_preserved_and_unknown_stays_unknown() {
        let before = observation(11, i32::MAX, &['a', 'b'], &['x', 'y']);
        for current in [10, 11] {
            assert_eq!(
                matches_observed_dust_day_projection(Some(&before), Some(&before), Some(current)),
                Some(true)
            );
            let changed = observation(11, i32::MAX, &['b', 'a'], &['x', 'y']);
            assert_eq!(
                matches_observed_dust_day_projection(Some(&before), Some(&changed), Some(current)),
                Some(false)
            );
            let changed = observation(current, i32::MAX, &[], &['x', 'y']);
            assert_eq!(
                matches_observed_dust_day_projection(Some(&before), Some(&changed), Some(current)),
                Some(false)
            );
        }
        assert_eq!(
            matches_observed_dust_day_projection(Some(&before), Some(&before), None),
            None
        );
        assert_eq!(
            matches_observed_dust_day_projection(None, Some(&before), Some(11)),
            None
        );
        assert_eq!(
            matches_observed_dust_day_projection(Some(&before), None, Some(11)),
            None
        );
    }
}
