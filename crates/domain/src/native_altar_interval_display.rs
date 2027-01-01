//! Read-only Blood Altar interval display.
//! Fixed fd72 BloodAltar.cs 33d3e36f5e7d4247c345986e4aa0f7abd10f3d87,
//! MaxRounds, NeedChoice and Interval. No run, choices, timers, or actors are created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedAltarKind {
    Infinite,
    Ultimate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AltarIntervalDisplay {
    pub displayed_round: u8,
    pub interval_ms: u32,
}

/// Original display for an existing, independently observed nonterminal round.
/// The returned duration is not a scheduled timer or ability to advance.
pub fn observed_altar_interval(
    kind: ObservedAltarKind,
    observed_round: u8,
) -> Option<AltarIntervalDisplay> {
    let max_rounds = match kind {
        ObservedAltarKind::Infinite => 15,
        ObservedAltarKind::Ultimate => 7,
    };
    if observed_round >= max_rounds {
        return None;
    }
    let interval_ms = match kind {
        ObservedAltarKind::Ultimate if (1..=5).contains(&observed_round) => 5000,
        _ => 3000,
    };
    Some(AltarIntervalDisplay {
        displayed_round: observed_round + 1,
        interval_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        AltarIntervalDisplay as Display, ObservedAltarKind as Kind,
        observed_altar_interval as observe,
    };

    #[test]
    fn fixed_source_interval_display_for_all_ordinary_rounds() {
        for round in 0..15 {
            assert_eq!(
                observe(Kind::Infinite, round),
                Some(Display {
                    displayed_round: round + 1,
                    interval_ms: 3000,
                })
            );
        }
        let ultimate = [3000, 5000, 5000, 5000, 5000, 5000, 3000];
        for (round, interval_ms) in ultimate.into_iter().enumerate() {
            assert_eq!(
                observe(Kind::Ultimate, round as u8),
                Some(Display {
                    displayed_round: round as u8 + 1,
                    interval_ms,
                })
            );
        }
    }

    #[test]
    fn no_interval_description_for_terminal_or_outside_rounds() {
        for round in [15, 16, u8::MAX] {
            assert_eq!(observe(Kind::Infinite, round), None);
        }
        for round in [7, 8, u8::MAX] {
            assert_eq!(observe(Kind::Ultimate, round), None);
        }
    }
}
