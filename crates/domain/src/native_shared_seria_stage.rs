//! Stage restriction of the existing ordinary shared Seria C21 candidate.
//! No balance mutation, persistent stage, gameplay action or transport.
use crate::{
    SERIA_SHOP,
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_shared_materials::{
        SeriaCubeExchangeCandidate, SharedMaterialActorScope, SharedMaterialBalances,
        SharedMaterialError, VerifiedSeriaCubeExchange, plan_seria_cube_exchange,
    },
    native_stage_manifest::{StageContentKey, StageManifest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedSeriaStageError {
    Original(SharedMaterialError),
    StageDenied(ContentAdmission),
}

/// Apply only the explicit server-owned stage rule to an already validated
/// ordinary original exchange candidate. The host must establish its actual
/// realm stage independently; this is not a durable receipt or live gate.
/// The original account/role/quantity/lock checks are kept in their order.
pub fn plan_seria_cube_exchange_with_stage(
    current: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    proof: VerifiedSeriaCubeExchange,
    policy: ProgressionPolicy,
    manifest: &StageManifest,
) -> Result<SeriaCubeExchangeCandidate, SharedSeriaStageError> {
    use SharedSeriaStageError as E;
    let candidate = plan_seria_cube_exchange(current, expected, proof).map_err(E::Original)?;
    let stage = manifest.admit(
        policy,
        StageContentKey::ShopOffer {
            shop: SERIA_SHOP,
            item: candidate.target().item(),
        },
        true,
    );
    if stage.admission != ContentAdmission::Allowed {
        return Err(E::StageDenied(stage.admission));
    }
    Ok(candidate)
}
