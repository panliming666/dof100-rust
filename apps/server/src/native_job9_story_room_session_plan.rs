//! Host-side checked descriptive candidate for ordinary C37/C45 only.
//! No live selection/authority, raw actor input, packet send, or durable write.
//! A concrete repository may use this only after its actual paid C16 commit
//! and fresh locked proof; decoding NPQ2 cannot issue a session token.
use dof100_domain::{
    AccountId, CharacterId, FatigueDay, NativeRealmKey,
    content_stage::ContentStage,
    native_early_story3145::{DUNGEON, MAZE, QUEST, route},
    native_early_story3145_run::{LoadObservation, MoveObservation, RoomVisit},
    native_entry_state::NativeEntryRoleState,
};
use dof100_storage::{
    native_job9_story_run_xp_candidate::{
        NativeJob9StoryObservedEvent as Event, NativeJob9StoryRunCandidateError,
        NativeJob9StoryRunXpCandidate,
    },
    native_pinned_job9_story_entry_codec::ValidatedNativePinnedJob9StoryEntryPayload,
};
use dof100_wire::{NativeStoryRoom45Request, NativeStoryRoom45Transition};
use std::num::NonZeroU64;

/// Descriptive revision tuple; only a concrete repository's real locked
/// observations can establish it. Future caller must also compare complete
/// current account/material/document/role data, not trust a revision tuple
/// supplied by the client. This helper cannot publish or restore authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryRoomEpoch {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub character: CharacterId,
    pub stage: ContentStage,
    pub stage_revision: u64,
    pub world_revision: u64,
    pub role_revision: u64,
    pub role_entry_revision: u64,
    pub roster_revision: u64,
    pub wallet_revision: u64,
    pub account_entry_revision: u64,
    pub material_revision: Option<u64>,
    pub shared_document_revision: NonZeroU64,
    pub day: FatigueDay,
}

/// Independently known source conditions for this specific closed ordinary
/// run. An omitted value is not false. Never derive this data from C37/C45.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryRoomEffects {
    pub selected_current_owner: Option<bool>,
    pub ordinary_story: Option<bool>,
    pub player_dead: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub broken_equipment: Option<bool>,
    pub auto_repair_contract_active: Option<bool>,
    pub elite_deployment_active: Option<bool>,
    pub team_buff_active: Option<bool>,
    pub privilege_buff_active: Option<bool>,
    pub special_room_active: Option<bool>,
    pub pending_story_object: Option<bool>,
    pub activity_side_effects_possible: Option<bool>,
    pub adventure_refresh_due: Option<bool>,
    pub festival_refresh_due: Option<bool>,
    pub pending_account_callback: Option<bool>,
}
impl NativeJob9StoryRoomEffects {
    fn supported(self) -> bool {
        self.selected_current_owner == Some(true)
            && self.ordinary_story == Some(true)
            && [
                self.player_dead,
                self.settlement_started,
                self.settlement_published,
                self.broken_equipment,
                self.auto_repair_contract_active,
                self.elite_deployment_active,
                self.team_buff_active,
                self.privilege_buff_active,
                self.special_room_active,
                self.pending_story_object,
                self.activity_side_effects_possible,
                self.adventure_refresh_due,
                self.festival_refresh_due,
                self.pending_account_callback,
            ]
            .iter()
            .all(|v| *v == Some(false))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9StoryRoomPlanError {
    InvalidEpoch,
    StaleEpoch,
    UnsupportedOrUnknownSideEffects,
    StaleVisit,
    InvalidMove,
    Observation(NativeJob9StoryRunCandidateError),
}

/// All current values must come from the same actual lock in a future
/// repository wrapper. This shape alone is not an authenticated observation.
pub struct NativeJob9StoryRoomCurrent<'a> {
    pub paid: &'a ValidatedNativePinnedJob9StoryEntryPayload,
    pub entry: &'a NativeEntryRoleState,
    pub epoch: NativeJob9StoryRoomEpoch,
    pub effects: NativeJob9StoryRoomEffects,
    pub observation_revision: u64,
}

/// Pure descriptive helper. A concrete host must create its own private
/// repository-bound session directly from actual successful C16 COMMIT;
/// never from a decoded payload or this public shape alone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9StoryRoomSessionPlan {
    epoch: NativeJob9StoryRoomEpoch,
    observation: NativeJob9StoryRunXpCandidate,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativeJob9StoryRoomPlan {
    before: NativeJob9StoryRoomSessionPlan,
    after: NativeJob9StoryRoomSessionPlan,
}
impl PendingNativeJob9StoryRoomPlan {
    pub fn before(&self) -> &NativeJob9StoryRoomSessionPlan {
        &self.before
    }
    pub fn after(&self) -> &NativeJob9StoryRoomSessionPlan {
        &self.after
    }
    pub fn changes_observation(&self) -> bool {
        self.before != self.after
    }
}
impl NativeJob9StoryRoomSessionPlan {
    pub fn prepare(
        paid: &ValidatedNativePinnedJob9StoryEntryPayload,
        entry: &NativeEntryRoleState,
        epoch: NativeJob9StoryRoomEpoch,
        effects: NativeJob9StoryRoomEffects,
    ) -> Result<Self, NativeJob9StoryRoomPlanError> {
        use NativeJob9StoryRoomPlanError as E;
        let id = paid.identity();
        if (
            epoch.realm,
            epoch.owner,
            epoch.character,
            epoch.role_revision,
            epoch.role_entry_revision,
            epoch.day,
        ) != (
            id.realm,
            id.owner,
            id.id,
            paid.revision(),
            paid.entry_revision(),
            paid.day(),
        ) || epoch.stage != ContentStage::Level100
            || epoch.stage_revision != 0
            || epoch.material_revision.is_none()
            || epoch.account_entry_revision != 0
        {
            return Err(E::InvalidEpoch);
        }
        if !effects.supported() {
            return Err(E::UnsupportedOrUnknownSideEffects);
        }
        let observation =
            NativeJob9StoryRunXpCandidate::new(paid, entry).map_err(E::Observation)?;
        Ok(Self { epoch, observation })
    }
    pub fn epoch(&self) -> NativeJob9StoryRoomEpoch {
        self.epoch
    }
    pub fn observation_revision(&self) -> u64 {
        self.observation.scope().observation_revision
    }
    pub fn visit(&self) -> RoomVisit {
        self.observation.visit()
    }
    pub fn loaded(&self) -> bool {
        self.observation.loaded()
    }
    fn checked_current(
        &self,
        current: NativeJob9StoryRoomCurrent<'_>,
    ) -> Result<(), NativeJob9StoryRoomPlanError> {
        use NativeJob9StoryRoomPlanError as E;
        if current.epoch != self.epoch
            || current.paid != self.observation.paid_witness()
            || current.entry != self.observation.paid_entry_witness()
        {
            return Err(E::StaleEpoch);
        }
        if current.observation_revision != self.observation_revision() {
            return Err(E::StaleVisit);
        }
        if !current.effects.supported() {
            return Err(E::UnsupportedOrUnknownSideEffects);
        }
        Ok(())
    }
    /// Reuse the same current-room and closed-effect predicate when a
    /// separate synthetic combat integration plans its first actor.
    /// The returned observer is descriptive, never authorization.
    pub fn observe_current_for_combat(
        &self,
        current: NativeJob9StoryRoomCurrent<'_>,
    ) -> Result<&NativeJob9StoryRunXpCandidate, NativeJob9StoryRoomPlanError> {
        self.checked_current(current)?;
        Ok(&self.observation)
    }

    fn plan(
        &self,
        event: Event,
    ) -> Result<PendingNativeJob9StoryRoomPlan, NativeJob9StoryRoomPlanError> {
        let result = self
            .observation
            .plan_event(self.observation.scope(), event)
            .map_err(NativeJob9StoryRoomPlanError::Observation)?;
        let after = Self {
            epoch: self.epoch,
            observation: result.after().clone(),
        };
        Ok(PendingNativeJob9StoryRoomPlan {
            before: self.clone(),
            after,
        })
    }
    /// C37 has no source-specific body-length condition in this path. The
    /// outer actual host must establish an accepted current map load.
    pub fn plan_loaded(
        &self,
        current: NativeJob9StoryRoomCurrent<'_>,
        load: LoadObservation,
    ) -> Result<PendingNativeJob9StoryRoomPlan, NativeJob9StoryRoomPlanError> {
        self.checked_current(current)?;
        self.plan(Event::Loaded(load))
    }
    /// Parse only the observed ordinary 64-byte cell shape (100-byte and
    /// layer variants remain unsupported here). Actual independent host
    /// movement gate/target/selection observation is still required.
    pub fn plan_move(
        &self,
        current: NativeJob9StoryRoomCurrent<'_>,
        body: &[u8],
        movement: MoveObservation,
    ) -> Result<PendingNativeJob9StoryRoomPlan, NativeJob9StoryRoomPlanError> {
        self.checked_current(current)?;
        validate_native_story_room_move(body, movement)?;
        self.plan(Event::Move(movement))
    }
}

/// Pure original ordinary movement body/target validation, no current-session proof.
pub fn validate_native_story_room_move(body:&[u8], movement:MoveObservation)->Result<(),NativeJob9StoryRoomPlanError>{
    use NativeJob9StoryRoomPlanError as E;
        let request = NativeStoryRoom45Request::decode(body).map_err(|_| E::InvalidMove)?;
        if request.raw().len() != 64 || request.transition() != NativeStoryRoom45Transition::Cell {
            return Err(E::InvalidMove);
        }
        let target = route(QUEST, DUNGEON, MAZE)
            .ok_or(E::InvalidMove)?
            .iter()
            .find(|r| (r.x, r.y) == (request.x(), request.y()))
            .ok_or(E::InvalidMove)?;
        if target.map != movement.to_map {
            return Err(E::InvalidMove);
        }
    Ok(())
}
