//! Fixed CN100 five-pit final result display. Source fd72
//! GameServer.Abaddon.cs (d08bfc0355f7f11664d3c1ec69fee2366862130b).
//! Inputs describe an independently observed finished result and its old
//! best value. No timer, run, reward, persisted record, or authority.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AbaddonClearDisplay {
    pub elapsed_ms: i32,
    pub displayed_best_ms: i32,
    pub new_record_label: bool,
}

/// Describe the source's best-time comparison only. A nonpositive old
/// value was not a prior record in the original comparison. The original
/// winning run requires positive elapsed time; this function never proves
/// that the run happened or stores its displayed value.
pub fn observe_abaddon_clear_display(
    dungeon: u32,
    elapsed_ms: i32,
    observed_prior_best_ms: Option<i32>,
) -> Option<AbaddonClearDisplay> {
    crate::native_abaddon_route_metadata::layout(dungeon)?;
    if elapsed_ms <= 0 {
        return None;
    }
    let prior = observed_prior_best_ms.unwrap_or(0);
    let new_record_label = prior <= 0 || elapsed_ms < prior;
    Some(AbaddonClearDisplay {
        elapsed_ms,
        displayed_best_ms: if new_record_label { elapsed_ms } else { prior },
        new_record_label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_result_or_strictly_faster_result_has_record_label() {
        for prior in [None, Some(i32::MIN), Some(0), Some(501)] {
            assert_eq!(
                observe_abaddon_clear_display(100000157, 500, prior),
                Some(AbaddonClearDisplay {
                    elapsed_ms: 500,
                    displayed_best_ms: 500,
                    new_record_label: true,
                })
            );
        }
    }

    #[test]
    fn equal_or_slower_result_preserves_prior_display() {
        for prior in [499, 500] {
            assert_eq!(
                observe_abaddon_clear_display(100000161, 500, Some(prior)),
                Some(AbaddonClearDisplay {
                    elapsed_ms: 500,
                    displayed_best_ms: prior,
                    new_record_label: false,
                })
            );
        }
    }

    #[test]
    fn source_layout_scope_and_elapsed_bounds() {
        for dungeon in 100000157..=100000161 {
            assert_eq!(
                observe_abaddon_clear_display(dungeon, i32::MAX, None),
                Some(AbaddonClearDisplay {
                    elapsed_ms: i32::MAX,
                    displayed_best_ms: i32::MAX,
                    new_record_label: true,
                })
            );
        }
        assert_eq!(observe_abaddon_clear_display(100000156, 1, None), None);
        assert_eq!(observe_abaddon_clear_display(100000162, 1, None), None);
        assert_eq!(observe_abaddon_clear_display(100000157, 0, None), None);
        assert_eq!(observe_abaddon_clear_display(100000157, -1, None), None);
    }
}
