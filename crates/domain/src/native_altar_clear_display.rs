//! Fixed CN100 altar result display, after an independently observed
//! completed result. BloodAltar.cs at fd72 (33d3e36f5e7d4247c345986e4aa0f7abd10f3d87).
//! No run, timer, winner, reward, state change, or permission is inferred.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AltarClearDisplay {
    pub elapsed_ms: u32,
    pub total_rounds: u8,
    pub personal_best_ms: u32,
}

/// Describe the original result fields. The caller must supply the already
/// observed elapsed time and the post-result saved best, if one was present.
/// This does not compute a new record, and an explicit zero is not missing.
pub fn observe_altar_clear_display(
    dungeon: u32,
    elapsed_ms: u32,
    saved_best_ms: Option<u32>,
) -> Option<AltarClearDisplay> {
    let total_rounds = match dungeon {
        11006 => 15,
        11007 => 7,
        _ => return None,
    };
    Some(AltarClearDisplay {
        elapsed_ms,
        total_rounds,
        personal_best_ms: saved_best_ms.unwrap_or(elapsed_ms),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_round_counts_and_absent_record_fallback() {
        assert_eq!(
            observe_altar_clear_display(11006, 12_345, None),
            Some(AltarClearDisplay {
                elapsed_ms: 12_345,
                total_rounds: 15,
                personal_best_ms: 12_345,
            })
        );
        assert_eq!(
            observe_altar_clear_display(11007, 23_456, None),
            Some(AltarClearDisplay {
                elapsed_ms: 23_456,
                total_rounds: 7,
                personal_best_ms: 23_456,
            })
        );
    }

    #[test]
    fn observed_saved_record_is_not_recomputed_or_normalized() {
        for saved in [0, 100, 200, u32::MAX] {
            assert_eq!(
                observe_altar_clear_display(11007, 200, Some(saved)),
                Some(AltarClearDisplay {
                    elapsed_ms: 200,
                    total_rounds: 7,
                    personal_best_ms: saved,
                })
            );
        }
    }

    #[test]
    fn display_has_no_timer_or_unknown_dungeon_fallback() {
        assert_eq!(
            observe_altar_clear_display(11006, u32::MAX, None)
                .unwrap()
                .personal_best_ms,
            u32::MAX
        );
        // The genuine source run samples positive elapsed before publishing.
        // This detached renderer preserves a supplied zero without declaring
        // it a valid run result.
        assert_eq!(
            observe_altar_clear_display(11006, 0, None)
                .unwrap()
                .elapsed_ms,
            0
        );
        assert_eq!(observe_altar_clear_display(11005, 123, None), None);
        assert_eq!(observe_altar_clear_display(11008, 123, None), None);
    }
}
