//! Original job9 tutorial10001 first-room wear candidate with the same
//! verified deterministic starter-instance rules as DGN3. No asset write.
use crate::{
    native_birth_item_ledger::BirthEquipmentInstance,
    native_dgn3_starter_wear::{
        NativeDgn3WearChange, NativeDgn3WearDraw, NativeDgn3WearError, plan_starter_wear_changes,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_job9_tutorial_wear_scope::{
        NativeJob9FirstWearObservation, NativeJob9WearError, NativeJob9WearRequest,
        NativeJob9WearScope, observe_native_job9_first_wear,
    },
    native_job9_tutorial_xp::NativeJob9TutorialXpLedger,
    native_level_progression::OriginalLevelXp,
};

/// Actual complete current six starter instances, not the historical birth
/// list as a replacement for unknown current equipment. The trusted host
/// must bind this observation to the same role/asset revision.
pub struct NativeJob9TutorialStarterWearObservation<'a> {
    pub scope: NativeJob9WearScope,
    pub profile: &'a NativeFreshRoleProfile,
    pub complete_starter_only: bool,
    pub instances: &'a [BirthEquipmentInstance],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9TutorialStarterWearError {
    Event(NativeJob9WearError),
    Assets(NativeDgn3WearError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9TutorialStarterWearPlan {
    pub scope: NativeJob9WearScope,
    /// A valid new first room death, even if its draw produces no wear.
    pub event: Option<NativeJob9FirstWearObservation>,
    pub changes: Vec<NativeDgn3WearChange>,
}

/// Verifies the same source-backed tutorial ledger/current XP and observed
/// owner/role/asset scope. Only a new first room death admits an independent
/// explicit RNG sample; subsequent/dead-actor replays may not draw. Reuse
/// the existing source-bounded six-instance planner without a second asset
/// state or RNG algorithm. This only returns an uncommitted candidate.
pub fn plan_native_job9_tutorial_starter_wear(
    ledger: &NativeJob9TutorialXpLedger,
    actual_xp: OriginalLevelXp,
    observed: &NativeJob9TutorialStarterWearObservation<'_>,
    request: NativeJob9WearRequest,
    draw: Option<NativeDgn3WearDraw>,
) -> Result<NativeJob9TutorialStarterWearPlan, NativeJob9TutorialStarterWearError> {
    use NativeJob9TutorialStarterWearError as E;
    let event = observe_native_job9_first_wear(ledger, actual_xp, observed.scope, request)
        .map_err(E::Event)?;
    let changes = plan_starter_wear_changes(
        observed.profile,
        observed.complete_starter_only,
        observed.instances,
        event.is_some(),
        draw,
    )
    .map_err(E::Assets)?;
    Ok(NativeJob9TutorialStarterWearPlan {
        scope: observed.scope,
        event,
        changes,
    })
}
