//! A023 fixed fd72 comparison of detached, already observed scalar values.
//! CharStore.BladeSong.cs NormalizeBladeSong clamps four existing numeric
//! values and leaves the guide preference unchanged. No state is created,
//! returned, written, or used to decide member or reward eligibility.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedBladeSongScalars {
    pub initial_level: i32,
    pub claimed_level_reward: i32,
    pub train_level: i32,
    pub train_exp: i64,
    pub guide_preference: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScalarNormalizationComparison {
    UnknownObservation,
    Different,
    MatchesSourceNormalization,
}

/// Compare only two independently observed numeric snapshots. A match
/// is not evidence of membership, a reward receipt, or a completed claim.
pub fn compare_observed_blade_song_scalars(
    before: Option<ObservedBladeSongScalars>,
    after: Option<ObservedBladeSongScalars>,
) -> ScalarNormalizationComparison {
    use ScalarNormalizationComparison::*;
    let (Some(before), Some(after)) = (before, after) else {
        return UnknownObservation;
    };
    if after.initial_level == before.initial_level.clamp(0, 100)
        && after.claimed_level_reward == before.claimed_level_reward.clamp(0, 100)
        && after.train_level == before.train_level.max(0)
        && after.train_exp == before.train_exp.max(0)
        && after.guide_preference == before.guide_preference
    {
        MatchesSourceNormalization
    } else {
        Different
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ScalarNormalizationComparison::*;

    #[test]
    fn detached_extremes_match_only_fixed_source_scalar_bounds() {
        let before = ObservedBladeSongScalars {
            initial_level: i32::MIN,
            claimed_level_reward: i32::MAX,
            train_level: i32::MIN,
            train_exp: i64::MIN,
            guide_preference: true,
        };
        let after = ObservedBladeSongScalars {
            initial_level: 0,
            claimed_level_reward: 100,
            train_level: 0,
            train_exp: 0,
            guide_preference: true,
        };
        assert_eq!(
            compare_observed_blade_song_scalars(Some(before), Some(after)),
            MatchesSourceNormalization
        );
        let before = ObservedBladeSongScalars {
            initial_level: i32::MAX,
            claimed_level_reward: i32::MIN,
            train_level: i32::MAX,
            train_exp: i64::MAX,
            guide_preference: false,
        };
        let after = ObservedBladeSongScalars {
            initial_level: 100,
            claimed_level_reward: 0,
            ..before
        };
        assert_eq!(
            compare_observed_blade_song_scalars(Some(before), Some(after)),
            MatchesSourceNormalization
        );
    }

    #[test]
    fn legal_scalars_and_guide_preference_keep_their_original_values() {
        // Synthetic detached scalar observations, not a reward/member record.
        let observed = ObservedBladeSongScalars {
            initial_level: 53,
            claimed_level_reward: 20,
            train_level: 4,
            train_exp: 500,
            guide_preference: true,
        };
        assert_eq!(
            compare_observed_blade_song_scalars(Some(observed), Some(observed)),
            MatchesSourceNormalization
        );
        for different in [
            ObservedBladeSongScalars {
                initial_level: 54,
                ..observed
            },
            ObservedBladeSongScalars {
                claimed_level_reward: 30,
                ..observed
            },
            ObservedBladeSongScalars {
                train_level: 5,
                ..observed
            },
            ObservedBladeSongScalars {
                train_exp: 501,
                ..observed
            },
            ObservedBladeSongScalars {
                guide_preference: false,
                ..observed
            },
        ] {
            assert_eq!(
                compare_observed_blade_song_scalars(Some(observed), Some(different)),
                Different
            );
        }
        let edge = ObservedBladeSongScalars {
            initial_level: 100,
            claimed_level_reward: 0,
            train_level: 0,
            train_exp: 0,
            guide_preference: false,
        };
        assert_eq!(
            compare_observed_blade_song_scalars(Some(edge), Some(edge)),
            MatchesSourceNormalization
        );
    }

    #[test]
    fn absent_observation_is_not_default_state() {
        let observed = ObservedBladeSongScalars {
            initial_level: 0,
            claimed_level_reward: 0,
            train_level: 0,
            train_exp: 0,
            guide_preference: false,
        };
        assert_eq!(
            compare_observed_blade_song_scalars(None, Some(observed)),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_blade_song_scalars(Some(observed), None),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_blade_song_scalars(None, None),
            UnknownObservation
        );
    }
}
