//! Stage-checked preparation of the existing closed ordinary C16 candidate.
//! No persistent stage, role write, actual entry or transport wiring.
use crate::{
    native_pinned_job9_quest_codec::ValidatedNativePinnedJob9QuestPayload,
    native_pinned_job9_story_entry_codec::{
        NativePinnedJob9StoryEntryCodec, NativePinnedJob9StoryEntryError,
        PendingNativeJob9StoryEntry, TrustedNativeJob9StoryEntrance,
    },
};
use dof100_domain::{
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_stage_manifest::{StageManifest, StageRoomKey},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStoryEntryStageError {
    Original(NativePinnedJob9StoryEntryError),
    StageDenied(ContentAdmission),
}

impl NativePinnedJob9StoryEntryCodec {
    /// The caller must independently establish the authoritative realm
    /// stage and own this immutable policy/manifest. This is only pure
    /// candidate preparation; historical storage remains CN100-only.
    /// Original request, role, revision and route checks always run first.
    pub fn plan_first_with_stage(
        &self,
        before_bytes: &[u8],
        before: &ValidatedNativePinnedJob9QuestPayload,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<PendingNativeJob9StoryEntry, NativeStoryEntryStageError> {
        use NativeStoryEntryStageError as E;
        let candidate = self
            .plan_first(before_bytes, before, observed, body)
            .map_err(E::Original)?;
        let after = candidate.after();
        // The canonical successful candidate is the route source, not raw
        // client fields and not a guessed historical dungeon catalog.
        let [quest] = after.quest().raw_accepted_quests() else {
            return Err(E::Original(
                NativePinnedJob9StoryEntryError::UnsupportedState,
            ));
        };
        let quest = u16::try_from(*quest)
            .map_err(|_| E::Original(NativePinnedJob9StoryEntryError::UnsupportedState))?;
        let decision = manifest.admit_room(
            policy,
            StageRoomKey::Story {
                quest,
                dungeon: u32::from(after.dungeon()),
                maze: after.maze(),
                map: after.first_map(),
            },
            true,
        );
        if decision.admission != ContentAdmission::Allowed {
            return Err(E::StageDenied(decision.admission));
        }
        Ok(candidate)
    }
}
