//! Explicit optional stage restrictions on the original 4873 new offer.
//! No quest acceptance, meeting, credit, settlement, or state write.
use crate::{
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_early_quest4873::{Offer, QUEST, QuestError, QuestScope, QuestSnapshot, offer},
    native_stage_manifest::{StageContentKey, StageManifest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyQuestOfferStageError {
    Original(QuestError),
    RoleBeyondStageCap,
    StageDenied(ContentAdmission),
}

/// The host must independently establish the authoritative realm stage and
/// the current role snapshot. This pure check preserves the original offer
/// errors and existing already-accepted behavior for compatible roles.
/// Only a NEW offer is subject to the explicit configured offer rule.
pub fn offer_with_stage(
    snapshot: QuestSnapshot<'_>,
    expected: QuestScope,
    policy: ProgressionPolicy,
    manifest: &StageManifest,
) -> Result<Offer, EarlyQuestOfferStageError> {
    use EarlyQuestOfferStageError as E;
    let original = offer(snapshot, expected).map_err(E::Original)?;
    if snapshot.level > policy.max_level() {
        return Err(E::RoleBeyondStageCap);
    }
    if original == Offer::EligibleNew {
        let stage = manifest.admit(policy, StageContentKey::QuestOffer { quest: QUEST }, true);
        if stage.admission != ContentAdmission::Allowed {
            return Err(E::StageDenied(stage.admission));
        }
    }
    Ok(original)
}
