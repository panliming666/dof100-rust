//! Same paid-role source-scoped run/XP observation. This is NOT a current-role
//! payload or durable receipt: ordinary combat has unmodeled durability,
//! drops, skill/asset and quest-side effects. Never persist this projection.
use crate::native_pinned_job9_story_entry_codec::ValidatedNativePinnedJob9StoryEntryPayload;
use dof100_domain::{
    AccountId, CharacterId, FatigueDay, NativeRealmKey,
    native_dgn3_xp::{
        NativeDgn3KillXpFacts, NativeDgn3RoleXpFacts, NativeDgn3XpError,
        observe_native_dgn3_kill_xp,
    },
    native_early_story3145::{ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST},
    native_early_story3145_run::{
        AdmissionObservation, CombatObservation, CombatResult, EarlyStoryRunObservation,
        LoadObservation, LoadResult, MoveObservation, RoomVisit, RunError,
    },
    native_entry_state::NativeEntryRoleState,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

/// Observer-local revision, distinct from the source paid role revision.
/// Trusted host issuer must independently establish actual current scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryProjectionScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub character: CharacterId,
    pub paid_role_revision: u64,
    pub day: FatigueDay,
    pub run: NonZeroU64,
    pub observation_revision: u64,
}

/// Independently observed explicit modifier and settlement facts, not client
/// toggles. This closed candidate supports only a known ordinary no-bonus run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryDeathFacts {
    pub opal_active: Option<bool>,
    pub growth_contract_active: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9StoryObservedEvent {
    Loaded(LoadObservation),
    Move(MoveObservation),
    Death {
        observation: CombatObservation,
        facts: NativeJob9StoryDeathFacts,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9StoryRunCandidateError {
    WrongPaidEntry,
    WrongScope,
    UnsupportedModifiersOrSettlement,
    Run(RunError),
    Experience(NativeDgn3XpError),
    RevisionOverflow,
    UnsupportedProgression,
}

/// A descriptive immutable projection, not a writable role. The prior NPQ2
/// remains the actual paid-admission witness; this type deliberately has no
/// encoding/restore or repository mutation API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryRunXpCandidate {
    paid: ValidatedNativePinnedJob9StoryEntryPayload,
    entry: NativeEntryRoleState,
    run: EarlyStoryRunObservation,
    projected_xp: OriginalLevelXp,
    observation_revision: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativeJob9StoryObservation {
    before: NativeJob9StoryRunXpCandidate,
    after: NativeJob9StoryRunXpCandidate,
    experience: Option<LevelProgressionPlan>,
}
impl PendingNativeJob9StoryObservation {
    pub fn before(&self) -> &NativeJob9StoryRunXpCandidate {
        &self.before
    }
    pub fn after(&self) -> &NativeJob9StoryRunXpCandidate {
        &self.after
    }
    pub fn xp_projection(&self) -> Option<&LevelProgressionPlan> {
        self.experience.as_ref()
    }
    pub fn changes_observation(&self) -> bool {
        self.before != self.after
    }
}
impl NativeJob9StoryRunXpCandidate {
    pub fn new(
        paid: &ValidatedNativePinnedJob9StoryEntryPayload,
        entry: &NativeEntryRoleState,
    ) -> Result<Self, NativeJob9StoryRunCandidateError> {
        use NativeJob9StoryRunCandidateError as E;
        let expected = NativeEntryRoleState::validate_first_story_entry(
            paid.quest().birth().profile(),
            paid.day(),
            156,
            155,
            paid.run(),
        )
        .map_err(|_| E::WrongPaidEntry)?;
        if *entry != expected
            || paid.revision() != 26
            || paid.entry_revision() != 1
            || paid.quest().raw_accepted_quests() != [3145]
            || !paid.quest().raw_completed_quests().is_empty()
            || paid.quest().live_progression().total_exp() != 1248
        {
            return Err(E::WrongPaidEntry);
        }
        let identity = paid.identity();
        // The typed NPQ2/NER2 pair is a validated description. The run
        // observer is not an authority and does not prove an SQL commit.
        let run = EarlyStoryRunObservation::start(AdmissionObservation {
            entry: StoryEntry {
                account: identity.owner,
                character: identity.id,
                stamp: paid.run(),
            },
            quest: QUEST,
            dungeon: DUNGEON,
            maze: MAZE,
            first_map: paid.first_map(),
            original_admission_confirmed: true,
        })
        .map_err(E::Run)?;
        Ok(Self {
            paid: paid.clone(),
            entry: entry.clone(),
            run,
            projected_xp: paid.quest().live_progression(),
            observation_revision: 0,
        })
    }
    pub fn paid_witness(&self) -> &ValidatedNativePinnedJob9StoryEntryPayload {
        &self.paid
    }
    pub fn paid_entry_witness(&self) -> &NativeEntryRoleState {
        &self.entry
    }
    pub fn scope(&self) -> NativeJob9StoryProjectionScope {
        let id = self.paid.identity();
        NativeJob9StoryProjectionScope {
            realm: id.realm,
            owner: id.owner,
            character: id.id,
            paid_role_revision: self.paid.revision(),
            day: self.paid.day(),
            run: self.paid.run(),
            observation_revision: self.observation_revision,
        }
    }
    pub fn projected_xp(&self) -> OriginalLevelXp {
        self.projected_xp
    }
    /// Descriptive current run view, not session authority or a restoration.
    pub fn run_observation(&self) -> &EarlyStoryRunObservation {
        &self.run
    }

    pub fn visit(&self) -> RoomVisit {
        self.run.visit()
    }
    pub fn loaded(&self) -> bool {
        self.run.loaded()
    }
    pub fn observed_placements(&self, map: u32) -> impl Iterator<Item = u16> + '_ {
        self.run.observed_placements(map)
    }
    /// Source membership of every hostile placement, not an actual clear.
    pub fn current_enemy_set_observed(&self) -> bool {
        self.run.current_enemy_set_observed()
    }
    pub fn plan_event(
        &self,
        scope: NativeJob9StoryProjectionScope,
        event: NativeJob9StoryObservedEvent,
    ) -> Result<PendingNativeJob9StoryObservation, NativeJob9StoryRunCandidateError> {
        use NativeJob9StoryRunCandidateError as E;
        if scope != self.scope() {
            return Err(E::WrongScope);
        }
        let mut after = self.clone();
        let mut experience = None;
        let changed = match event {
            NativeJob9StoryObservedEvent::Loaded(observed) => {
                match after.run.observe_load(observed).map_err(E::Run)? {
                    LoadResult::Loaded => true,
                    LoadResult::AlreadyLoaded => false,
                }
            }
            NativeJob9StoryObservedEvent::Move(observed) => {
                after.run.observe_move(observed).map_err(E::Run)?;
                true
            }
            NativeJob9StoryObservedEvent::Death { observation, facts } => {
                if (
                    facts.opal_active,
                    facts.growth_contract_active,
                    facts.settlement_started,
                    facts.settlement_published,
                ) != (Some(false), Some(false), Some(false), Some(false))
                {
                    return Err(E::UnsupportedModifiersOrSettlement);
                }
                match after.run.observe_combat(observation).map_err(E::Run)? {
                    CombatResult::AlreadyObserved => false,
                    CombatResult::Observed(actor) => {
                        let current = CurrentRoomObservation {
                            entry: self.visit().entry,
                            quest: QUEST,
                            dungeon: DUNGEON,
                            maze: MAZE,
                            map: self.visit().map,
                            phase: RoomPhase::Loaded,
                            selected: true,
                            ordinary_story: true,
                            active_eligible_quest: true,
                            completed_quest: false,
                        };
                        let source = observe_native_dgn3_kill_xp(
                            current,
                            ActorObservation {
                                entry: observation.visit.entry,
                                map: observation.visit.map,
                                placement: observation.placement,
                                template: observation.template,
                            },
                            NativeDgn3KillXpFacts {
                                role: NativeDgn3RoleXpFacts {
                                    entry: Some(current.entry),
                                    job: Some(9),
                                    raw_grow: Some(0),
                                    progression: Some(self.projected_xp),
                                    difficulty: Some(0),
                                    opal_active: facts.opal_active,
                                },
                                first_death_observed: Some(true),
                                settlement_started: facts.settlement_started,
                                settlement_published: facts.settlement_published,
                                growth_contract_active: facts.growth_contract_active,
                            },
                        )
                        .map_err(E::Experience)?;
                        if actor != source.actor
                            || source.progression != self.projected_xp
                            || source.original_character_at_cap
                        {
                            return Err(E::UnsupportedProgression);
                        }
                        let plan = self
                            .projected_xp
                            .plan_verified_amount(u64::from(source.after_known_modifiers_exp));
                        // Do not cap an alternative legal actor order to the
                        // single observed trace. This is not applied skills/growth.
                        after.projected_xp = plan.after;
                        experience = Some(plan);
                        true
                    }
                }
            }
        };
        if changed {
            after.observation_revision = after
                .observation_revision
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?;
        }
        Ok(PendingNativeJob9StoryObservation {
            before: self.clone(),
            after,
            experience,
        })
    }
}
