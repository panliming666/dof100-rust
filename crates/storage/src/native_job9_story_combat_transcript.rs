//! Closed ordinary DGN3 transcript projection, not a role, receipt, or session.
//! Every observation must come from an independently trusted actual host.
//! No restoration into a live observer, persistence, reward or wire action.
use crate::{
    native_job9_story_run_xp_candidate::{
        NativeJob9StoryObservedEvent as Event, NativeJob9StoryRunCandidateError,
        NativeJob9StoryRunXpCandidate,
    },
    native_pinned_job9_first_combat_codec::NativeJob9FirstCombatFacts,
    native_pinned_job9_story_entry_codec::ValidatedNativePinnedJob9StoryEntryPayload,
};
use dof100_domain::{
    native_dgn3_ground_ledger::{
        NativeDgn3GroundLedger, NativeDgn3GroundLedgerError, NativeDgn3GroundRecord,
    },
    native_dgn3_ground_roll::NativeDgn3GroundRollCandidate,
    native_dgn3_starter_wear::{
        NativeDgn3WearDraw, NativeDgn3WearError, NativeDgn3WearRequest, NativeDgn3WearScope,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST, route,
    },
    native_early_story3145_run::{CombatObservation, RoomVisit},
    native_entry_state::NativeEntryRoleState,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_starter_move::NativeStarterMoveState,
    native_story::RoomPhase,
};

/// Distinct observational revision, never a durable role revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryTranscriptStamp {
    pub scope: crate::native_job9_story_run_xp_candidate::NativeJob9StoryProjectionScope,
    pub projected_role_revision: u64,
    pub projected_asset_revision: u64,
    pub transcript_revision: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoryTranscriptError {
    Run(NativeJob9StoryRunCandidateError),
    Ground(NativeDgn3GroundLedgerError),
    Wear(NativeDgn3WearError),
    WrongScope,
    UnsupportedRoute,
    UnknownEffects,
    GroundMismatch,
    WearPending,
    InvalidWearOutcome,
    CurrentMismatch,
}
/// This represents an observed outcome only. A positive projected wear can
/// have a known rollback; an unknown commit must stop observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedStoryWear {
    KnownCommitted(NativeDgn3WearDraw),
    KnownNoChange(NativeDgn3WearDraw),
    KnownRolledBack(NativeDgn3WearDraw),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoryTranscriptRecord {
    Loaded(RoomVisit),
    Moved(RoomVisit),
    Death {
        event: CombatObservation,
        projected_xp: OriginalLevelXp,
        new_ground: Vec<NativeDgn3GroundRecord>,
    },
    Wear {
        event: CombatObservation,
        outcome: ObservedStoryWear,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryTranscriptProjection {
    run: NativeJob9StoryRunXpCandidate,
    ground: NativeDgn3GroundLedger,
    // Historical projected starter rows only; not the live role's assets.
    starter: NativeStarterMoveState,
    records: Vec<StoryTranscriptRecord>,
    awaiting_wear: Option<CombatObservation>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryTranscriptDeath {
    after: StoryTranscriptProjection,
    xp: Option<LevelProgressionPlan>,
    appended: Vec<NativeDgn3GroundRecord>,
}
impl StoryTranscriptDeath {
    pub fn after(&self) -> &StoryTranscriptProjection {
        &self.after
    }
    pub fn xp_projection(&self) -> Option<&LevelProgressionPlan> {
        self.xp.as_ref()
    }
    pub fn appended_observations(&self) -> &[NativeDgn3GroundRecord] {
        &self.appended
    }
}
fn closed(f: NativeJob9FirstCombatFacts) -> bool {
    [
        f.activity_side_effects_possible,
        f.adventure_refresh_due,
        f.festival_refresh_due,
        f.pending_account_callback,
        f.pet_or_other_quest_side_effects_possible,
        f.repair_contract_active,
        f.broken_equipment,
        f.special_run_active,
        f.death.opal_active,
        f.death.growth_contract_active,
        f.death.settlement_started,
        f.death.settlement_published,
    ]
    .iter()
    .all(|v| *v == Some(false))
}
impl StoryTranscriptProjection {
    /// Fresh descriptive history only; cannot decode or restore a live run.
    pub fn from_paid(
        paid: &ValidatedNativePinnedJob9StoryEntryPayload,
        entry: &NativeEntryRoleState,
    ) -> Result<Self, StoryTranscriptError> {
        let run =
            NativeJob9StoryRunXpCandidate::new(paid, entry).map_err(StoryTranscriptError::Run)?;
        let ground =
            NativeDgn3GroundLedger::from_admitted_run(paid.identity().realm, run.run_observation())
                .map_err(StoryTranscriptError::Ground)?;
        Ok(Self {
            run,
            ground,
            starter: paid.quest().live_starter().clone(),
            records: Vec::new(),
            awaiting_wear: None,
        })
    }
    pub fn run(&self) -> &NativeJob9StoryRunXpCandidate {
        &self.run
    }
    pub fn records(&self) -> &[StoryTranscriptRecord] {
        &self.records
    }
    pub fn ground_observations(&self) -> &[NativeDgn3GroundRecord] {
        self.ground.all_rows()
    }
    pub fn projected_starter(&self) -> &NativeStarterMoveState {
        &self.starter
    }
    pub fn stamp(&self) -> StoryTranscriptStamp {
        // Closed route can only have 28 deaths and six positive wear writes.
        StoryTranscriptStamp {
            scope: self.run.scope(),
            projected_role_revision: self.run.scope().paid_role_revision
                + self.ground.observed_death_count() as u64
                + self.starter.scope().revision,
            projected_asset_revision: self.starter.scope().revision,
            transcript_revision: self.records.len() as u64,
        }
    }
    pub fn awaiting_first_room_wear(&self) -> bool {
        self.awaiting_wear.is_some()
    }
    /// Verify independent complete current facts against this projection.
    /// Matching values do not establish a real commit, grant, or live run.
    pub fn verify_current(
        &self,
        stamp: StoryTranscriptStamp,
        xp: OriginalLevelXp,
        starter: &NativeStarterMoveState,
    ) -> Result<(), StoryTranscriptError> {
        if stamp != self.stamp() || xp != self.run.projected_xp() || starter != &self.starter {
            return Err(StoryTranscriptError::CurrentMismatch);
        }
        Ok(())
    }
    /// Closed first traversal only. No arbitrary backward/revisit history.
    pub fn plan_room(
        &self,
        stamp: StoryTranscriptStamp,
        event: Event,
    ) -> Result<Self, StoryTranscriptError> {
        use StoryTranscriptError as E;
        if stamp != self.stamp() {
            return Err(E::WrongScope);
        }
        if self.awaiting_first_room_wear() {
            return Err(E::WearPending);
        }
        if let Event::Move(move_event) = event {
            let rooms = route(QUEST, DUNGEON, MAZE).ok_or(E::UnsupportedRoute)?;
            let index = rooms
                .iter()
                .position(|room| room.map == self.run.visit().map)
                .ok_or(E::UnsupportedRoute)?;
            if !self.run.current_enemy_set_observed()
                || rooms.get(index + 1).map(|room| room.map) != Some(move_event.to_map)
            {
                return Err(E::UnsupportedRoute);
            }
        } else if !matches!(event, Event::Loaded(_)) {
            return Err(E::UnsupportedRoute);
        }
        let p = self
            .run
            .plan_event(self.run.scope(), event)
            .map_err(E::Run)?;
        let mut after = self.clone();
        if p.changes_observation() {
            after.run = p.after().clone();
            after.records.push(match event {
                Event::Loaded(_) => StoryTranscriptRecord::Loaded(after.run.visit()),
                Event::Move(_) => StoryTranscriptRecord::Moved(after.run.visit()),
                Event::Death { .. } => return Err(E::UnsupportedRoute),
            });
        }
        Ok(after)
    }
    fn room(&self) -> CurrentRoomObservation {
        CurrentRoomObservation {
            entry: self.run.visit().entry,
            quest: QUEST,
            dungeon: DUNGEON,
            maze: MAZE,
            map: self.run.visit().map,
            phase: RoomPhase::Loaded,
            selected: true,
            ordinary_story: true,
            active_eligible_quest: true,
            completed_quest: false,
        }
    }
    fn actor(e: CombatObservation) -> ActorObservation {
        ActorObservation {
            entry: e.visit.entry,
            map: e.visit.map,
            placement: e.placement,
            template: e.template,
        }
    }
    /// Both existing observers must agree on each unique death. Ground rows
    /// are observations, including zero-drop death; no pickup or payout.
    pub fn plan_death(
        &self,
        stamp: StoryTranscriptStamp,
        event: CombatObservation,
        facts: NativeJob9FirstCombatFacts,
        roll: Option<&NativeDgn3GroundRollCandidate>,
    ) -> Result<StoryTranscriptDeath, StoryTranscriptError> {
        use StoryTranscriptError as E;
        if stamp != self.stamp() {
            return Err(E::WrongScope);
        }
        if !closed(facts) {
            return Err(E::UnknownEffects);
        }
        let prior = self.run.observed_placements(event.visit.map).count();
        let p = self
            .run
            .plan_event(
                self.run.scope(),
                Event::Death {
                    observation: event,
                    facts: facts.death,
                },
            )
            .map_err(E::Run)?;
        if p.changes_observation() {
            if self.awaiting_first_room_wear() {
                return Err(E::WearPending);
            }
            let source = roll.ok_or(E::GroundMismatch)?;
            if source.current() != self.room()
                || source.source() != Self::actor(event)
                || source.facts().character_level != Some(self.run.projected_xp().level())
            {
                return Err(E::GroundMismatch);
            }
        }
        let g = self
            .ground
            .plan_death(self.ground.stamp(), self.run.run_observation(), event, roll)
            .map_err(E::Ground)?;
        if g.next_run() != p.after().run_observation()
            || g.changes_observation() != p.changes_observation()
        {
            return Err(E::GroundMismatch);
        }
        let mut after = self.clone();
        if p.changes_observation() {
            after.run = p.after().clone();
            after.ground = g.after().clone();
            if prior == 0 {
                after.awaiting_wear = Some(event);
            }
            after.records.push(StoryTranscriptRecord::Death {
                event,
                projected_xp: after.run.projected_xp(),
                new_ground: g.appended().to_vec(),
            });
        }
        Ok(StoryTranscriptDeath {
            after,
            xp: p.xp_projection().copied(),
            appended: g.appended().to_vec(),
        })
    }
    /// Independently observed result of the original first-room wear attempt.
    /// No writer, RNG generator, recovery receipt, or retry is provided.
    pub fn plan_wear(
        &self,
        stamp: StoryTranscriptStamp,
        event: CombatObservation,
        facts: NativeJob9FirstCombatFacts,
        outcome: ObservedStoryWear,
    ) -> Result<Self, StoryTranscriptError> {
        use StoryTranscriptError as E;
        if stamp != self.stamp() {
            return Err(E::WrongScope);
        }
        if !closed(facts) {
            return Err(E::UnknownEffects);
        }
        if self.awaiting_wear != Some(event) {
            return Err(E::InvalidWearOutcome);
        }
        let draw = match outcome {
            ObservedStoryWear::KnownCommitted(draw)
            | ObservedStoryWear::KnownNoChange(draw)
            | ObservedStoryWear::KnownRolledBack(draw) => draw,
        };
        let mut projected = self.starter.clone();
        let plan = projected
            .apply_dgn3_first_wear(NativeDgn3WearRequest {
                scope: NativeDgn3WearScope {
                    role_revision: stamp.projected_role_revision,
                    assets: projected.scope(),
                },
                room: self.room(),
                actor: Self::actor(event),
                first_confirmed_actor_death: Some(true),
                preceding_room_deaths: Some(0),
                scene_removal: Some(false),
                alive: Some(true),
                settlement_started: Some(false),
                settlement_published: Some(false),
                acceleration_active: Some(false),
                draw: Some(draw),
            })
            .map_err(E::Wear)?;
        let changed = !plan.changes.is_empty();
        let mut after = self.clone();
        match outcome {
            ObservedStoryWear::KnownCommitted(_) if changed => after.starter = projected,
            ObservedStoryWear::KnownNoChange(_) if !changed => {}
            ObservedStoryWear::KnownRolledBack(_) if changed => {}
            _ => return Err(E::InvalidWearOutcome),
        }
        after.awaiting_wear = None;
        after
            .records
            .push(StoryTranscriptRecord::Wear { event, outcome });
        Ok(after)
    }
    /// Only a complete original hostile set and consumed first-room wear
    /// evidence. Does NOT mark ready, settle, or authorize C46.
    pub fn complete_observation(&self) -> bool {
        self.awaiting_wear.is_none()
            && self.ground.observed_death_count() == 28
            && self.run.current_enemy_set_observed()
            && route(QUEST, DUNGEON, MAZE)
                .and_then(|rooms| rooms.last())
                .is_some_and(|room| room.map == self.run.visit().map)
    }
}
