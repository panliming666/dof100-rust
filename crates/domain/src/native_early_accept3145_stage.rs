//! Stage-compatible preparation of only the original new C31 quest3145.
//! No acceptance write, quest progress, run, grant or response publication.
use crate::{
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_early_accept3145::{
        AcceptanceCandidate, AcceptanceError, AcceptanceScope, TrustedAcceptanceSnapshot, plan,
    },
    native_early_story3145::{DUNGEON, MAZE, QUEST},
    native_stage_manifest::{StageContentKey, StageManifest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyAccept3145StageError {
    Original(AcceptanceError),
    StageDenied(ContentAdmission),
}

/// New acceptance inherits the exact same explicit route requirement as
/// the separately checked C16 candidate. Replays and original child
/// bookkeeping are not new offers. The caller independently establishes
/// authoritative stage; no role level is present in this source snapshot.
pub fn plan_with_stage(
    snapshot: &TrustedAcceptanceSnapshot,
    expected: AcceptanceScope,
    requested: u16,
    policy: ProgressionPolicy,
    manifest: &StageManifest,
) -> Result<AcceptanceCandidate, EarlyAccept3145StageError> {
    use EarlyAccept3145StageError as E;
    let candidate = plan(snapshot, expected, requested).map_err(E::Original)?;
    if candidate.appended_requested_quest() {
        let stage = manifest.admit(
            policy,
            StageContentKey::Story {
                quest: QUEST,
                dungeon: DUNGEON,
                maze: MAZE,
            },
            true,
        );
        if stage.admission != ContentAdmission::Allowed {
            return Err(E::StageDenied(stage.admission));
        }
    }
    Ok(candidate)
}
