//! Fixed source Elf Song base lobby counter display, before any separately
//! verified reopen-window adjustment. No entry, wave, resource, reward,
//! research, owner, qualification, runtime state, or response is created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedElfSongCounters {
    pub entries: Option<i32>,
    pub bonus_entries: Option<i32>,
    pub best: Option<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ElfSongBaseCounterDisplay {
    /// Original base display only; it is not an entry allowance or the
    /// final live reopen-window counter.
    pub base_remaining: Option<u8>,
    pub best_cleared: Option<u8>,
}

/// Source ElfDefense03.Projection uses a wide signed subtraction and
/// clamps to a display byte. The source's already observed best progresses
/// independently and is clamped to its fixed thirty stages.
pub fn describe_elf_song_base_counters(
    observed: ObservedElfSongCounters,
) -> ElfSongBaseCounterDisplay {
    let base_remaining = match (observed.entries, observed.bonus_entries) {
        (Some(entries), Some(bonus)) => {
            Some((5i64 + i64::from(bonus) - i64::from(entries)).clamp(0, 255) as u8)
        }
        _ => None,
    };
    let best_cleared = observed.best.map(|best| best.clamp(0, 30) as u8);
    ElfSongBaseCounterDisplay {
        base_remaining,
        best_cleared,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_counter_source_wide_arithmetic_and_best_are_independent() {
        for (entries, bonus, best, remaining, score) in [
            (0, 0, 0, 5, 0),
            (5, 0, 29, 0, 29),
            (5, 2, 30, 2, 30),
            (8, 2, 31, 0, 30),
            (i32::MIN, i32::MAX, -1, 255, 0),
            (i32::MAX, i32::MIN, i32::MAX, 0, 30),
        ] {
            assert_eq!(
                describe_elf_song_base_counters(ObservedElfSongCounters {
                    entries: Some(entries),
                    bonus_entries: Some(bonus),
                    best: Some(best),
                }),
                ElfSongBaseCounterDisplay {
                    base_remaining: Some(remaining),
                    best_cleared: Some(score),
                }
            );
        }
    }

    #[test]
    fn unknown_observations_do_not_become_default_entries_or_best() {
        assert_eq!(
            describe_elf_song_base_counters(ObservedElfSongCounters {
                entries: Some(5),
                bonus_entries: None,
                best: Some(30),
            }),
            ElfSongBaseCounterDisplay {
                base_remaining: None,
                best_cleared: Some(30),
            }
        );
        assert_eq!(
            describe_elf_song_base_counters(ObservedElfSongCounters {
                entries: Some(0),
                bonus_entries: Some(0),
                best: None,
            }),
            ElfSongBaseCounterDisplay {
                base_remaining: Some(5),
                best_cleared: None,
            }
        );
    }
}
