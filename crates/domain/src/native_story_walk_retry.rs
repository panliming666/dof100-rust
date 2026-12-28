//! Original ordinary story walk retry lifecycle, detached from host authority.
//! Reference: fixed C# GameServer.SirocoQuestChain.cs StoryWalkStep,
//! CanRetryStoryWalk and RetryStoryWalkAsync (68d38fbd5e2a26e6cbef6a500325a27299ddac1f).
//! Inputs are observations for a trusted live caller, not a request or a
//! persisted role. There is deliberately no serde implementation, store
//! access, clock override, or readiness mutation. A location match is never
//! evidence of a successful save; only the actual current owner's store may
//! commit that separately.

const MAX_RETRY_MS: u64 = 2000;

/// Already observed current-session conditions. The host must obtain these
/// from its own authoritative session, quest catalog and physical row; they
/// must never be derived solely from a client message or a saved retry.
#[derive(Clone, Copy)]
pub struct WalkFacts {
    pub town_phase: bool,
    pub current_owner: bool,
    pub runtime_accepted: bool,
    pub stored_accepted: bool,
    pub stored_completed: bool,
    pub character_eligible: bool,
    pub requirements_met: bool,
    pub already_ready: bool,
}

impl WalkFacts {
    fn permits_retry(self) -> bool {
        self.town_phase
            && self.current_owner
            && self.runtime_accepted
            && self.stored_accepted
            && !self.stored_completed
            && self.character_eligible
            && self.requirements_met
            && !self.already_ready
    }
}

/// Opaque connection-local retry observation. `Owner` must identify the
/// actual selected role and current session generation, not just a role id.
/// This value is not an authorization, cannot be deserialized, and has no
/// public fields. Discard it on disconnect, reselection or phase change.
pub struct PendingStoryWalk<Owner> {
    owner: Owner,
    quest: u32,
    town: u32,
    area: u32,
    encountered_ms: u64,
}

/// A single movement observation either retains or consumes the retry. A
/// match only means that the original conditions were observed together.
/// It must not be published or committed without a fresh physical CAS check.
pub enum MovementObservation<Owner> {
    Retain(PendingStoryWalk<Owner>),
    Discard,
    MatchingLocation,
}

impl<Owner: Eq> PendingStoryWalk<Owner> {
    /// Called only after the host has validated the original real encounter.
    /// A fresh valid unmet encounter replaces its own previous pending value.
    /// The tick must come from the host's monotonic session clock.
    pub fn observe_encounter(
        owner: Owner,
        quest: u32,
        area: (u32, u32),
        now_ms: u64,
        valid_original_encounter: bool,
        at_destination: bool,
        facts: WalkFacts,
    ) -> Option<Self> {
        if !matches!(quest, 3160 | 3162)
            || !valid_original_encounter
            || at_destination
            || !facts.permits_retry()
        {
            return None;
        }
        Some(Self {
            owner,
            quest,
            town: area.0,
            area: area.1,
            encountered_ms: now_ms,
        })
    }

    /// Called after the host adopts an actual validated town movement.
    /// Consumes the pending observation on a match, even when the subsequent
    /// real store write fails, preserving the source no-retry-after-save rule.
    /// The pending value is also discarded on stale or changed authority.
    pub fn observe_movement(
        self,
        owner: &Owner,
        quest: u32,
        area: (u32, u32),
        now_ms: u64,
        at_destination: bool,
        facts: WalkFacts,
    ) -> MovementObservation<Owner> {
        if &self.owner != owner
            || self.quest != quest
            || (self.town, self.area) != area
            || !facts.permits_retry()
            || now_ms
                .checked_sub(self.encountered_ms)
                .is_none_or(|elapsed| elapsed > MAX_RETRY_MS)
        {
            return MovementObservation::Discard;
        }
        if at_destination {
            MovementObservation::MatchingLocation
        } else {
            MovementObservation::Retain(self)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Detached booleans model the source predicate only. No role, runtime,
    // request, store, actual completion or permission is created.
    const FACTS: WalkFacts = WalkFacts {
        town_phase: true,
        current_owner: true,
        runtime_accepted: true,
        stored_accepted: true,
        stored_completed: false,
        character_eligible: true,
        requirements_met: true,
        already_ready: false,
    };

    fn observed(tick: u64) -> PendingStoryWalk<u8> {
        PendingStoryWalk::observe_encounter(1, 3160, (40, 3), tick, true, false, FACTS).unwrap()
    }

    #[test]
    fn original_retry_includes_exact_two_seconds_but_not_later() {
        let p = observed(100);
        let MovementObservation::Retain(p) =
            p.observe_movement(&1, 3160, (40, 3), 2000, false, FACTS)
        else {
            panic!("unreached original location should retain the observation");
        };
        assert!(matches!(
            p.observe_movement(&1, 3160, (40, 3), 2100, true, FACTS),
            MovementObservation::MatchingLocation
        ));
        assert!(matches!(
            observed(100).observe_movement(&1, 3160, (40, 3), 2101, true, FACTS),
            MovementObservation::Discard
        ));
        assert!(matches!(
            observed(100).observe_movement(&1, 3160, (40, 3), 99, true, FACTS),
            MovementObservation::Discard
        ));
    }

    #[test]
    fn pending_never_survives_changed_owner_quest_or_region() {
        for (owner, quest, area) in [
            (2, 3160, (40, 3)),
            (1, 3162, (40, 3)),
            (1, 3160, (40, 1)),
            (1, 3160, (39, 3)),
        ] {
            assert!(matches!(
                observed(100).observe_movement(&owner, quest, area, 101, true, FACTS),
                MovementObservation::Discard
            ));
        }
    }

    #[test]
    fn encounter_and_retry_require_every_original_observed_condition() {
        let invalid = [
            WalkFacts {
                town_phase: false,
                ..FACTS
            },
            WalkFacts {
                current_owner: false,
                ..FACTS
            },
            WalkFacts {
                runtime_accepted: false,
                ..FACTS
            },
            WalkFacts {
                stored_accepted: false,
                ..FACTS
            },
            WalkFacts {
                stored_completed: true,
                ..FACTS
            },
            WalkFacts {
                character_eligible: false,
                ..FACTS
            },
            WalkFacts {
                requirements_met: false,
                ..FACTS
            },
            WalkFacts {
                already_ready: true,
                ..FACTS
            },
        ];
        for facts in invalid {
            assert!(
                PendingStoryWalk::observe_encounter(1, 3162, (40, 1), 100, true, false, facts)
                    .is_none()
            );
            assert!(matches!(
                observed(100).observe_movement(&1, 3160, (40, 3), 101, true, facts),
                MovementObservation::Discard
            ));
        }
        assert!(
            PendingStoryWalk::observe_encounter(1, 3161, (40, 3), 100, true, false, FACTS)
                .is_none()
        );
        assert!(
            PendingStoryWalk::observe_encounter(1, 3160, (40, 3), 100, false, false, FACTS)
                .is_none()
        );
        assert!(
            PendingStoryWalk::observe_encounter(1, 3160, (40, 3), 100, true, true, FACTS).is_none()
        );
    }

    #[test]
    fn a_fresh_original_encounter_can_replace_an_expired_observation() {
        let mut pending = Some(observed(100));
        let prior = pending.take().unwrap();
        assert!(matches!(
            prior.observe_movement(&1, 3160, (40, 3), 3000, true, FACTS),
            MovementObservation::Discard
        ));
        assert!(pending.is_none());
        pending = PendingStoryWalk::observe_encounter(1, 3160, (40, 3), 3000, true, false, FACTS);
        // MatchingLocation does not return another pending value: the
        // original retry consumes it before any independent store attempt,
        // including a failed store attempt. We do not simulate a save.
        let prior = pending.take().unwrap();
        assert!(matches!(
            prior.observe_movement(&1, 3160, (40, 3), 3001, true, FACTS),
            MovementObservation::MatchingLocation
        ));
        assert!(pending.is_none());
    }
}
