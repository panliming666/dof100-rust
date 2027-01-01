//! Black Crow source rescue-helper usage display, fixed fd72.
//! BlackCrowRun.Rescue.cs 721e018cde4a5ad456739940f1ee322ef8658c0b.
//! Only the already observed helper's used count and original displayed
//! limit. This does not select or generate helpers, determine skill use,
//! change cooldowns, resolve a route, or confer any permission.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RescueUsageDisplay {
    pub used: i32,
    pub source_limit: i32,
}

/// Project an externally observed rescued helper and use counter. Unknown
/// observations are not assigned an active helper or a default limit.
pub fn observed_rescue_usage(
    observed_helper: Option<u32>,
    observed_used: Option<i32>,
) -> Option<RescueUsageDisplay> {
    let source_limit = match observed_helper? {
        109070020..=109070023 | 109070025 => 2,
        109070024 => 1,
        _ => return None,
    };
    let used = observed_used?;
    if !(0..=source_limit).contains(&used) {
        return None;
    }
    Some(RescueUsageDisplay { used, source_limit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_usage_display_has_the_exact_six_helper_limits() {
        let source = [
            (109070020, 2),
            (109070021, 2),
            (109070022, 2),
            (109070023, 2),
            (109070024, 1),
            (109070025, 2),
        ];
        for (id, limit) in source {
            for used in 0..=limit {
                assert_eq!(
                    observed_rescue_usage(Some(id), Some(used)),
                    Some(RescueUsageDisplay {
                        used,
                        source_limit: limit
                    })
                );
            }
            assert_eq!(observed_rescue_usage(Some(id), Some(limit + 1)), None);
        }
    }

    #[test]
    fn helper_and_used_observations_are_both_required() {
        for id in [0, 109070019, 109070026, u32::MAX] {
            assert!(observed_rescue_usage(Some(id), Some(0)).is_none());
        }
        assert!(observed_rescue_usage(None, Some(0)).is_none());
        assert!(observed_rescue_usage(Some(109070024), None).is_none());
        assert!(observed_rescue_usage(Some(109070024), Some(-1)).is_none());
    }
}
