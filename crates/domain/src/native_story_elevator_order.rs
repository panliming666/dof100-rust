//! Read-only description of already observed ordinary elevator story ordering.
//! This does not construct a current room, actor, removal, progress, or reward;
//! it is not an eligibility predicate or an event dispatcher.

/// Metadata of an independently observed successful business event. A replay
/// acknowledgement is not a new removal and must not be represented as one.
/// No raw response or actor identity is accepted by this summary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElevatorStoryObservation {
    FinalCompletionDisplay,
    FinalRemoval { reward_free: Option<bool> },
    GuardRemoval { reward_free: Option<bool> },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElevatorStoryOrder {
    NothingObserved,
    IncompleteObservation,
    FinalObserved,
    FinalThenGuardObserved,
    ContradictoryObservation,
}

/// Describe a chronological, independently collected observation of successful
/// source business events. The fixed original sends the completion display
/// before final removal, and the hidden guard can be removed only after final
/// removal. No reward accompanies either removal. Unknown reward metadata is
/// insufficient to report a complete observation. An empty or partial history
/// may reflect an interrupted observer; it is not permission to continue.
pub fn describe_elevator_story_order(events: &[ElevatorStoryObservation]) -> ElevatorStoryOrder {
    use ElevatorStoryObservation::*;
    use ElevatorStoryOrder::*;
    let mut stage = 0;
    let mut incomplete = false;
    for event in events {
        match (stage, event) {
            (0, FinalCompletionDisplay) => stage = 1,
            (1, FinalRemoval { reward_free }) | (2, GuardRemoval { reward_free }) => {
                match reward_free {
                    Some(false) => return ContradictoryObservation,
                    None => incomplete = true,
                    Some(true) => {}
                }
                stage += 1;
            }
            _ => return ContradictoryObservation,
        }
    }
    if incomplete {
        return IncompleteObservation;
    }
    match stage {
        0 => NothingObserved,
        1 => IncompleteObservation,
        2 => FinalObserved,
        3 => FinalThenGuardObserved,
        _ => ContradictoryObservation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_observation_requires_order_and_known_zero_reward() {
        use ElevatorStoryObservation::*;
        use ElevatorStoryOrder::*;
        let final_remove = FinalRemoval {
            reward_free: Some(true),
        };
        let guard_remove = GuardRemoval {
            reward_free: Some(true),
        };
        assert_eq!(describe_elevator_story_order(&[]), NothingObserved);
        assert_eq!(
            describe_elevator_story_order(&[FinalCompletionDisplay]),
            IncompleteObservation
        );
        assert_eq!(
            describe_elevator_story_order(&[FinalCompletionDisplay, final_remove]),
            FinalObserved
        );
        assert_eq!(
            describe_elevator_story_order(&[FinalCompletionDisplay, final_remove, guard_remove]),
            FinalThenGuardObserved
        );
        assert_eq!(
            describe_elevator_story_order(&[
                FinalCompletionDisplay,
                FinalRemoval { reward_free: None },
                guard_remove
            ]),
            IncompleteObservation
        );
        assert_eq!(
            describe_elevator_story_order(&[
                FinalCompletionDisplay,
                final_remove,
                GuardRemoval { reward_free: None }
            ]),
            IncompleteObservation
        );
    }

    #[test]
    fn out_of_order_new_removal_or_reward_is_contradictory() {
        use ElevatorStoryObservation::*;
        use ElevatorStoryOrder::*;
        let final_remove = FinalRemoval {
            reward_free: Some(true),
        };
        let guard_remove = GuardRemoval {
            reward_free: Some(true),
        };
        for events in [
            vec![guard_remove],
            vec![final_remove],
            vec![FinalCompletionDisplay, guard_remove],
            vec![FinalCompletionDisplay, FinalCompletionDisplay],
            vec![FinalCompletionDisplay, final_remove, final_remove],
            vec![
                FinalCompletionDisplay,
                final_remove,
                guard_remove,
                guard_remove,
            ],
            vec![
                FinalCompletionDisplay,
                FinalRemoval {
                    reward_free: Some(false),
                },
            ],
            vec![
                FinalCompletionDisplay,
                final_remove,
                GuardRemoval {
                    reward_free: Some(false),
                },
            ],
        ] {
            assert_eq!(
                describe_elevator_story_order(&events),
                ContradictoryObservation
            );
        }
    }
}
