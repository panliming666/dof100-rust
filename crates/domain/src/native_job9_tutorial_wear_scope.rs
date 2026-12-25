//! Original job9 tutorial first-room wear event boundary, not an equipment
//! change, RNG, role/event authority, storage, or protocol receipt.
use crate::{
    native_job9_tutorial_xp::{
        NativeJob9TutorialScope, NativeJob9TutorialXpError, NativeJob9TutorialXpLedger,
        TrustedJob9TutorialDeath,
    },
    native_level_progression::OriginalLevelXp,
    native_starter_move::StarterMoveScope,
    native_tutorial::ordinary_tutorial,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9WearScope {
    pub role_revision: u64,
    pub assets: StarterMoveScope,
}

/// Explicit trusted host facts, never inferred from the raw C39 request.
/// The existing J9T1 death projection verifies the same run and current
/// role XP and distinguishes a newly observed death from a replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9WearRequest {
    pub scope: NativeJob9WearScope,
    pub death: TrustedJob9TutorialDeath,
    pub alive: Option<bool>,
    pub scene_removal: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub acceleration_active: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9WearError {
    WrongScope,
    UnknownFacts,
    Ineligible,
    InvalidRoute,
    Death(NativeJob9TutorialXpError),
}

/// Source-eligible first death; NOT a trusted RNG outcome or equipment
/// snapshot. Private fields prevent constructing it without the checks.
/// A future transaction must verify the actual role/starter instances
/// and consume this boundary and independent RNG sample exactly once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9FirstWearObservation {
    scope: NativeJob9WearScope,
    tutorial: NativeJob9TutorialScope,
    prior_tutorial_revision: u64,
    map: u32,
    actor: u16,
}

impl NativeJob9FirstWearObservation {
    pub fn scope(self) -> NativeJob9WearScope {
        self.scope
    }
    pub fn tutorial(self) -> NativeJob9TutorialScope {
        self.tutorial
    }
    pub fn prior_tutorial_revision(self) -> u64 {
        self.prior_tutorial_revision
    }
    pub fn map(self) -> u32 {
        self.map
    }
    pub fn actor(self) -> u16 {
        self.actor
    }
}

/// C39 only attempts wear for the first confirmed hostile death in each
/// actually loaded map, except 7115. Job9's 10001 is not 7115. Use the
/// existing verified complete J9T1 event ledger to derive first-in-room
/// instead of accepting an extra caller-provided death count or flag.
/// Neither the existing pure ledger nor this boundary commits any event.
pub fn observe_native_job9_first_wear(
    ledger: &NativeJob9TutorialXpLedger,
    actual_xp: OriginalLevelXp,
    observed_scope: NativeJob9WearScope,
    request: NativeJob9WearRequest,
) -> Result<Option<NativeJob9FirstWearObservation>, NativeJob9WearError> {
    use NativeJob9WearError as E;
    let tutorial = ledger.scope();
    if observed_scope != request.scope
        || observed_scope.assets.owner != tutorial.owner
        || observed_scope.assets.character != tutorial.character
        || request.death.scope != tutorial
    {
        return Err(E::WrongScope);
    }
    let (Some(alive), Some(removal), Some(started), Some(published), Some(acceleration)) = (
        request.alive,
        request.scene_removal,
        request.settlement_started,
        request.settlement_published,
        request.acceleration_active,
    ) else {
        return Err(E::UnknownFacts);
    };
    if !alive || removal || started || published || acceleration {
        return Err(E::Ineligible);
    }
    // Reuse the existing canonical checks, exact room, current XP, actor and
    // revision. A same-current-room replay has no new progression.
    let plan = ledger
        .plan_observed_death(request.death, actual_xp)
        .map_err(E::Death)?;
    if plan.progression().is_none() {
        return Ok(None);
    }
    let loaded = ledger.loaded_room().ok_or(E::InvalidRoute)?;
    let route = ordinary_tutorial(9).ok_or(E::InvalidRoute)?;
    if route.dungeon != 10001 || loaded.map != request.death.map {
        return Err(E::InvalidRoute);
    }
    let index = route
        .rooms
        .iter()
        .position(|room| *room == loaded)
        .ok_or(E::InvalidRoute)?;
    let previous_count: usize = route.rooms[..index]
        .iter()
        .map(|room| room.enemies.len())
        .sum();
    let credited = usize::try_from(ledger.credited_count()).map_err(|_| E::InvalidRoute)?;
    let prior = credited
        .checked_sub(previous_count)
        .ok_or(E::InvalidRoute)?;
    if prior >= loaded.enemies.len() {
        return Err(E::InvalidRoute);
    }
    if prior != 0 {
        return Ok(None);
    }
    Ok(Some(NativeJob9FirstWearObservation {
        scope: request.scope,
        tutorial,
        prior_tutorial_revision: ledger.revision(),
        map: loaded.map,
        actor: request.death.actor,
    }))
}
