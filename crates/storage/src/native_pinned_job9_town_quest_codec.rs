//! NTQ1: one original 3145 acceptance after the verified NTW1 Town move.
//! No current persistence, C31 ACK, actual selected-role lease or paid entry.
use crate::{
    native_birth_codec::crc32,
    native_pinned_job9_town_move_codec::{
        MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES, NativePinnedJob9TownMoveCodec,
        NativePinnedJob9TownMoveError, ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{
    native_early_accept3145::{self, AcceptanceError, AcceptanceScope, TrustedAcceptanceSnapshot},
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_move::NativeStarterMoveState,
};
use std::num::NonZeroU64;

const HEADER: usize = 36;
const BEFORE_REVISION: u64 = 25;
const AFTER_REVISION: u64 = 26;
const QUEST_REVISION: u64 = 1;
pub const MAX_NATIVE_PINNED_JOB9_TOWN_QUEST_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES + HEADER + 4;

/// Descriptive input from an independent trusted selected-role/entry owner.
/// This is not a wire identity, a current lease, or a grant of eligibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeJob9TownQuest {
    pub selection: NativePinnedLiveSelection,
    pub selection_generation: NonZeroU64,
    pub entry_revision: u64,
    pub town: u16,
    pub area: u16,
    pub ready: bool,
    pub no_active_run: bool,
    pub original_eligible: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9TownQuestError {
    TownMove(NativePinnedJob9TownMoveError),
    Acceptance(AcceptanceError),
    WrongScope,
    WrongGate,
    UnsupportedQuest,
    UnsupportedState,
    InvalidPayload,
    NonCanonicalPayload,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9TownQuest {
    prior: ValidatedNativePinnedJob9TownMove,
    prior_bytes: Vec<u8>,
}

impl ValidatedNativePinnedJob9TownQuest {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.prior.identity()
    }

    pub fn revision(&self) -> u64 {
        AFTER_REVISION
    }

    pub fn quest_revision(&self) -> u64 {
        QUEST_REVISION
    }

    pub fn prior_move(&self) -> &ValidatedNativePinnedJob9TownMove {
        &self.prior
    }

    pub fn prior_bytes(&self) -> &[u8] {
        &self.prior_bytes
    }

    pub fn live_starter(&self) -> &NativeStarterMoveState {
        self.prior.live_starter()
    }

    pub fn live_progression(&self) -> OriginalLevelXp {
        self.prior.historical_terminal().live_progression()
    }

    pub fn live_gold(&self) -> u32 {
        // Same verified tutorial-terminal closed role. This transition grants
        // no item, EXP, gold, Cera or shared material and changes no asset.
        0
    }

    pub fn current_skills(&self) -> &[InitialSkill] {
        self.prior.historical_terminal().current_skills()
    }

    pub fn current_skill_paid_sp(&self) -> u16 {
        self.prior.historical_terminal().current_skill_paid_sp()
    }

    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[native_early_accept3145::QUEST as u32]
    }

    pub fn raw_completed_quests(&self) -> &[u32] {
        self.prior.historical_terminal().raw_completed_quests()
    }

    pub fn quest_ready(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedJob9TownQuest {
    trusted: TrustedNativeJob9TownQuest,
    after: ValidatedNativePinnedJob9TownQuest,
    bytes: Vec<u8>,
}

impl PendingNativePinnedJob9TownQuest {
    pub fn after(&self) -> &ValidatedNativePinnedJob9TownQuest {
        &self.after
    }

    pub fn after_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

pub struct NativePinnedJob9TownQuestCodec {
    generation: NonZeroU64,
    moved: NativePinnedJob9TownMoveCodec,
}

impl NativePinnedJob9TownQuestCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        Ok(Self {
            generation,
            moved: NativePinnedJob9TownMoveCodec::new(generation, profile_id)
                .map_err(E::TownMove)?,
        })
    }

    fn check_gate(
        identity: &NativePinnedRosterMember,
        revision: u64,
        trusted: TrustedNativeJob9TownQuest,
        quest: u16,
    ) -> Result<(), NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        if quest != native_early_accept3145::QUEST {
            return Err(E::UnsupportedQuest);
        }
        if (identity.realm, identity.owner, identity.id, revision)
            != (
                trusted.selection.realm,
                trusted.selection.owner,
                trusted.selection.character,
                trusted.selection.expected_role_revision,
            )
        {
            return Err(E::WrongScope);
        }
        if trusted.town != 38
            || trusted.area != 0
            || trusted.entry_revision != 0
            || !trusted.ready
            || !trusted.no_active_run
            || !trusted.original_eligible
        {
            return Err(E::WrongGate);
        }
        Ok(())
    }

    fn derive(
        &self,
        prior_bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<ValidatedNativePinnedJob9TownQuest, NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        let prior = self
            .moved
            .decode(prior_bytes, identity, BEFORE_REVISION)
            .map_err(E::TownMove)?;
        // Use the original acceptance contract at the *actual moved role*
        // revision25. Never call it against the older terminal revision24
        // or replace the moved starter state with historical equipment.
        let scope = AcceptanceScope {
            owner: identity.owner,
            character: identity.id,
            revision: prior.revision(),
        };
        let terminal = prior.historical_terminal();
        let snapshot = TrustedAcceptanceSnapshot::new(
            scope,
            true,
            true,
            terminal.raw_accepted_quests(),
            terminal.raw_completed_quests(),
        )
        .map_err(E::Acceptance)?;
        let plan = native_early_accept3145::plan(&snapshot, scope, native_early_accept3145::QUEST)
            .map_err(E::Acceptance)?;
        if !plan.changed()
            || !plan.appended_requested_quest()
            || !plan.appended_children().is_empty()
            || plan.accepted_candidate() != [native_early_accept3145::QUEST]
            || prior.revision().checked_add(1) != Some(AFTER_REVISION)
        {
            return Err(E::UnsupportedState);
        }
        Ok(ValidatedNativePinnedJob9TownQuest {
            prior,
            prior_bytes: prior_bytes.to_vec(),
        })
    }

    fn encode(
        &self,
        after: &ValidatedNativePinnedJob9TownQuest,
    ) -> Result<Vec<u8>, NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        let len = u32::try_from(after.prior_bytes.len()).map_err(|_| E::InvalidPayload)?;
        let mut out = Vec::with_capacity(HEADER + after.prior_bytes.len() + 4);
        out.extend_from_slice(b"NTQ1");
        out.extend_from_slice(&self.generation.get().to_le_bytes());
        out.extend_from_slice(&AFTER_REVISION.to_le_bytes());
        out.extend_from_slice(&QUEST_REVISION.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&native_early_accept3145::QUEST.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&after.prior_bytes);
        let crc = crc32(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }

    pub fn plan_first(
        &self,
        before_bytes: &[u8],
        before: &ValidatedNativePinnedJob9TownMove,
        trusted: TrustedNativeJob9TownQuest,
        quest: u16,
    ) -> Result<PendingNativePinnedJob9TownQuest, NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        Self::check_gate(before.identity(), before.revision(), trusted, quest)?;
        let after = self.derive(before_bytes, before.identity())?;
        if after.prior_move() != before {
            return Err(E::UnsupportedState);
        }
        let bytes = self.encode(&after)?;
        if self.decode(&bytes, before.identity(), AFTER_REVISION)? != after {
            return Err(E::NonCanonicalPayload);
        }
        Ok(PendingNativePinnedJob9TownQuest {
            trusted,
            after,
            bytes,
        })
    }

    pub fn revalidate_first(
        &self,
        before_bytes: &[u8],
        before: &ValidatedNativePinnedJob9TownMove,
        trusted: TrustedNativeJob9TownQuest,
        quest: u16,
        pending: &PendingNativePinnedJob9TownQuest,
    ) -> Result<(), NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        if &self.plan_first(before_bytes, before, trusted, quest)? != pending {
            return Err(E::WrongScope);
        }
        Ok(())
    }

    /// No-op replay only at the actual current role version26; no award or
    /// second commit proposal. A new current selection is independently required.
    pub fn verify_replay(
        &self,
        current_bytes: &[u8],
        current: &ValidatedNativePinnedJob9TownQuest,
        trusted: TrustedNativeJob9TownQuest,
        quest: u16,
    ) -> Result<(), NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        Self::check_gate(current.identity(), current.revision(), trusted, quest)?;
        if self.decode(current_bytes, current.identity(), current.revision())? != *current {
            return Err(E::NonCanonicalPayload);
        }
        let scope = AcceptanceScope {
            owner: current.identity().owner,
            character: current.identity().id,
            revision: current.revision(),
        };
        let snapshot = TrustedAcceptanceSnapshot::new(
            scope,
            true,
            trusted.original_eligible,
            current.raw_accepted_quests(),
            current.raw_completed_quests(),
        )
        .map_err(E::Acceptance)?;
        let plan = native_early_accept3145::plan(&snapshot, scope, quest).map_err(E::Acceptance)?;
        if plan.changed() || plan.accepted_candidate() != [native_early_accept3145::QUEST] {
            return Err(E::UnsupportedState);
        }
        Ok(())
    }

    /// Canonical payload, not a current live session authorization.
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        role_revision: u64,
    ) -> Result<ValidatedNativePinnedJob9TownQuest, NativePinnedJob9TownQuestError> {
        use NativePinnedJob9TownQuestError as E;
        if !(HEADER + 4..=MAX_NATIVE_PINNED_JOB9_TOWN_QUEST_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"NTQ1"
            || role_revision != AFTER_REVISION
            || u64::from_le_bytes(read(bytes, 4)?) != self.generation.get()
            || u64::from_le_bytes(read(bytes, 12)?) != AFTER_REVISION
            || u64::from_le_bytes(read(bytes, 20)?) != QUEST_REVISION
            || u16::from_le_bytes(read(bytes, 32)?) != native_early_accept3145::QUEST
            || bytes[34..36] != [0, 0]
        {
            return Err(E::InvalidPayload);
        }
        let len =
            usize::try_from(u32::from_le_bytes(read(bytes, 28)?)).map_err(|_| E::InvalidPayload)?;
        let end = HEADER.checked_add(len).ok_or(E::InvalidPayload)?;
        if end.checked_add(4) != Some(bytes.len())
            || u32::from_le_bytes(read(bytes, end)?) != crc32(&bytes[..end])
        {
            return Err(E::InvalidPayload);
        }
        let after = self.derive(&bytes[HEADER..end], identity)?;
        if self.encode(&after)?.as_slice() != bytes {
            return Err(E::NonCanonicalPayload);
        }
        Ok(after)
    }
}

fn read<const N: usize>(
    bytes: &[u8],
    at: usize,
) -> Result<[u8; N], NativePinnedJob9TownQuestError> {
    use NativePinnedJob9TownQuestError as E;
    let end = at.checked_add(N).ok_or(E::InvalidPayload)?;
    bytes
        .get(at..end)
        .ok_or(E::InvalidPayload)?
        .try_into()
        .map_err(|_| E::InvalidPayload)
}
