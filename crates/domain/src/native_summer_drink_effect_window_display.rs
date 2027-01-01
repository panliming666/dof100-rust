//! Fixed fd72 summer drink effect-window description only.
//! SummerFruit.Pvf.cs compares existing observed Unix-millisecond deadlines.
//! GameServer.StorySettlement.cs documents the original conditional 3x
//! positive clear-EXP rule; EpicFactor's 2x is the source's explicit
//! adaptation for its two supported drop contexts, not a general probability.
//! No time is sampled, stored or extended; no reward, RNG, or item is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedDrinkEffect {
    OrdinaryPositiveClearExperience,
    SourceAdaptedEpicFactor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedDeadline {
    Absent,
    UnixMilliseconds(i64),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrinkEffectWindowDisplay {
    UnknownObservation,
    OutsideObservedWindow,
    WithinObservedWindow { source_factor_description: u8 },
}

/// A detached description of an independently observed source deadline.
/// This result does not determine whether any reward context is eligible,
/// grant the effect, calculate a reward, use a potion or apply a multiplier.
pub fn describe_observed_drink_effect(
    effect: ObservedDrinkEffect,
    deadline: ObservedDeadline,
    observed_now_ms: Option<i64>,
) -> DrinkEffectWindowDisplay {
    use DrinkEffectWindowDisplay::*;
    let Some(now) = observed_now_ms.filter(|&v| v >= 0) else {
        return UnknownObservation;
    };
    match deadline {
        ObservedDeadline::Unknown => UnknownObservation,
        ObservedDeadline::Absent => OutsideObservedWindow,
        ObservedDeadline::UnixMilliseconds(until) if until > now => {
            let source_factor_description = match effect {
                ObservedDrinkEffect::OrdinaryPositiveClearExperience => 3,
                ObservedDrinkEffect::SourceAdaptedEpicFactor => 2,
            };
            WithinObservedWindow {
                source_factor_description,
            }
        }
        ObservedDeadline::UnixMilliseconds(_) => OutsideObservedWindow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DrinkEffectWindowDisplay::*;
    use ObservedDrinkEffect::*;

    #[test]
    fn original_independent_strict_deadline_boundaries() {
        for (effect, factor) in [
            (OrdinaryPositiveClearExperience, 3),
            (SourceAdaptedEpicFactor, 2),
        ] {
            for (until, expected) in [
                (99, OutsideObservedWindow),
                (100, OutsideObservedWindow),
                (
                    101,
                    WithinObservedWindow {
                        source_factor_description: factor,
                    },
                ),
                (i64::MIN, OutsideObservedWindow),
                (
                    i64::MAX,
                    WithinObservedWindow {
                        source_factor_description: factor,
                    },
                ),
            ] {
                assert_eq!(
                    describe_observed_drink_effect(
                        effect,
                        ObservedDeadline::UnixMilliseconds(until),
                        Some(100)
                    ),
                    expected
                );
            }
            assert_eq!(
                describe_observed_drink_effect(effect, ObservedDeadline::Absent, Some(100)),
                OutsideObservedWindow
            );
            assert_eq!(
                describe_observed_drink_effect(effect, ObservedDeadline::Unknown, Some(100)),
                UnknownObservation
            );
        }
    }

    #[test]
    fn unknown_time_and_exact_expiry_never_extend_an_observation() {
        let deadline = ObservedDeadline::UnixMilliseconds(101);
        assert_eq!(
            describe_observed_drink_effect(OrdinaryPositiveClearExperience, deadline, None),
            UnknownObservation
        );
        assert_eq!(
            describe_observed_drink_effect(SourceAdaptedEpicFactor, deadline, Some(-1)),
            UnknownObservation
        );
        assert_eq!(
            describe_observed_drink_effect(SourceAdaptedEpicFactor, deadline, Some(101)),
            OutsideObservedWindow
        );
        assert_eq!(
            describe_observed_drink_effect(SourceAdaptedEpicFactor, deadline, Some(102)),
            OutsideObservedWindow
        );
    }
}
