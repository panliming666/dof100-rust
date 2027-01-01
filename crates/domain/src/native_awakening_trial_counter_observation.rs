//! Compare existing Awakening Trial cumulative kill counters, not actor events.
//! Fixed fd72 GameServer.AwakeningTrial.cs de67cb08cd4f68f42e7a93cd0f76a79c65c0b76d
//! and GameSession.cs 97a1066d64b71d98a9fc48ede9b46bbeb4247227 (signed Kills).
//! The source increments on each distinct real opponent and not scene dummies.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedTrialCounters {
    /// Independently observed count of the three actual source opponents.
    pub observed_distinct_opponents: u8,
    pub recorded_kills: i32,
}

/// Compare already observed counters of the same existing trial only.
/// Input opponent count is externally observed, never inferred from ids,
/// scene removal, or the cumulative kill value. No new count is returned.
pub fn matches_observed_trial_kill_delta(
    before: Option<ObservedTrialCounters>,
    after: Option<ObservedTrialCounters>,
) -> Option<bool> {
    let before = before?;
    let after = after?;
    if before.observed_distinct_opponents > 3
        || after.observed_distinct_opponents > 3
        || before.recorded_kills < 0
        || after.recorded_kills < 0
    {
        return None;
    }
    let Some(opponent_delta) = after
        .observed_distinct_opponents
        .checked_sub(before.observed_distinct_opponents)
    else {
        return Some(false);
    };
    Some(after.recorded_kills.checked_sub(before.recorded_kills) == Some(i32::from(opponent_delta)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counters(opponents: u8, kills: i32) -> Option<ObservedTrialCounters> {
        Some(ObservedTrialCounters {
            observed_distinct_opponents: opponents,
            recorded_kills: kills,
        })
    }

    #[test]
    fn observed_unique_opponent_deltas_and_no_extra_scene_kill() {
        for start in 0..=3 {
            for finish in start..=3 {
                assert_eq!(
                    matches_observed_trial_kill_delta(
                        counters(start, i32::from(start)),
                        counters(finish, i32::from(finish))
                    ),
                    Some(true)
                );
            }
        }
        // Once the three opponent observations are complete, a scene
        // observation must not add a fourth combat kill or replay a kill.
        assert_eq!(
            matches_observed_trial_kill_delta(counters(3, 3), counters(3, 3)),
            Some(true)
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(3, 3), counters(3, 4)),
            Some(false)
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(1, 1), counters(2, 1)),
            Some(false)
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(2, 2), counters(1, 1)),
            Some(false)
        );
    }

    #[test]
    fn unknown_or_invalid_observations_do_not_establish_a_delta() {
        assert_eq!(
            matches_observed_trial_kill_delta(None, counters(0, 0)),
            None
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(0, 0), None),
            None
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(4, 4), counters(4, 4)),
            None
        );
        assert_eq!(
            matches_observed_trial_kill_delta(counters(0, -1), counters(1, 0)),
            None
        );
    }
}
