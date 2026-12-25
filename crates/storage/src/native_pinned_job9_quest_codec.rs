//! NPQ1 closed current state after original C31 3145 acceptance.
//! Validated data/proposals only; never proof of actual selection or payment.
use crate::{
    native_birth_codec::crc32,
    native_pinned_birth_codec::ValidatedNativePinnedBirthPayload,
    native_pinned_job9_tutorial_codec::{
        MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES, NativePinnedJob9TutorialCodec,
        NativePinnedJob9TutorialCodecError, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition,
    native_early_accept3145::{self, AcceptanceError, AcceptanceScope, TrustedAcceptanceSnapshot},
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::FreshStarterAttributes,
    native_starter_move::NativeStarterMoveState,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPQ1";
const HEADER: usize = 26;
pub const MAX_NATIVE_PINNED_JOB9_QUEST_BYTES: usize = MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES + 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9QuestCodecError {
    Tutorial(NativePinnedJob9TutorialCodecError),
    Acceptance(AcceptanceError),
    WrongScope,
    StaleRole,
    NotComplete,
    UnsupportedState,
    InvalidMagic,
    RulesMismatch,
    RevisionMismatch,
    ChecksumMismatch,
    TooLarge,
    Truncated,
    NonCanonicalPayload,
    CurrentChanged,
}
impl From<NativePinnedJob9TutorialCodecError> for NativePinnedJob9QuestCodecError {
    fn from(error: NativePinnedJob9TutorialCodecError) -> Self {
        Self::Tutorial(error)
    }
}
impl From<AcceptanceError> for NativePinnedJob9QuestCodecError {
    fn from(error: AcceptanceError) -> Self {
        Self::Acceptance(error)
    }
}

/// Sole current closed quest state, with historic terminal XP distinguished
/// from current XP. These fields cannot be arbitrarily replaced/restored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9QuestPayload {
    generation: NonZeroU64,
    historical: ValidatedNativePinnedJob9TutorialPayload,
    historical_bytes: Vec<u8>,
    revision: u64,
    quest_revision: u64,
    progression: OriginalLevelXp,
    gold: u32,
    skills: Vec<InitialSkill>,
    paid_sp: u16,
    starter: NativeStarterMoveState,
    accepted: Vec<u32>,
    completed: Vec<u32>,
}
impl ValidatedNativePinnedJob9QuestPayload {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.historical.identity()
    }
    pub fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.historical.birth()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn quest_revision(&self) -> u64 {
        self.quest_revision
    }
    pub fn historical_terminal(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.historical
    }
    pub fn historical_bytes(&self) -> &[u8] {
        &self.historical_bytes
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }
    pub fn live_gold(&self) -> u32 {
        self.gold
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        &self.skills
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.paid_sp
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.starter
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &self.accepted
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &self.completed
    }
    pub fn quest_ready(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativeJob9QuestAcceptance {
    before: ValidatedNativePinnedJob9TutorialPayload,
    before_bytes: Vec<u8>,
    selection: NativePinnedLiveSelection,
    after: ValidatedNativePinnedJob9QuestPayload,
    after_bytes: Vec<u8>,
}
impl PendingNativeJob9QuestAcceptance {
    pub fn before(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedJob9QuestPayload {
        &self.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }
}

pub struct NativePinnedJob9QuestCodec {
    generation: NonZeroU64,
    tutorial: NativePinnedJob9TutorialCodec,
}
impl NativePinnedJob9QuestCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9QuestCodecError> {
        Ok(Self {
            generation,
            tutorial: NativePinnedJob9TutorialCodec::new(generation, profile_id)?,
        })
    }
    fn candidate(
        &self,
        terminal_bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<ValidatedNativePinnedJob9QuestPayload, NativePinnedJob9QuestCodecError> {
        use NativePinnedJob9QuestCodecError as E;
        let historical = self.tutorial.decode(terminal_bytes, identity, 24)?;
        let ledger = historical.ledger().ok_or(E::NotComplete)?;
        if !historical.tutorial_finished()
            || !ledger.is_complete()
            || ledger.revision() != 23
            || historical.live_progression().total_exp() != 1248
            || historical.live_progression().level() != 2
            || historical.current_skill_paid_sp() != 0
            || historical.current_skills().len() != 22
            || historical.live_starter().scope().revision != 0
            || historical.live_starter().instances() != historical.birth().items().instances()
            || !historical.raw_accepted_quests().is_empty()
            || !historical.raw_completed_quests().is_empty()
        {
            return Err(E::UnsupportedState);
        }
        let scope = AcceptanceScope {
            owner: identity.owner,
            character: identity.id,
            revision: 24,
        };
        // Exact closed fixture state; independent caller selection authority
        // is still required by the actual repository before any operation.
        let trusted = TrustedAcceptanceSnapshot::new(
            scope,
            true,
            true,
            historical.raw_accepted_quests(),
            historical.raw_completed_quests(),
        )?;
        let plan = native_early_accept3145::plan(&trusted, scope, native_early_accept3145::QUEST)?;
        if !plan.changed()
            || !plan.appended_requested_quest()
            || !plan.appended_children().is_empty()
            || plan.accepted_candidate() != [3145]
        {
            return Err(E::UnsupportedState);
        }
        Ok(ValidatedNativePinnedJob9QuestPayload {
            generation: self.generation,
            revision: 25,
            quest_revision: 1,
            progression: historical.live_progression(),
            gold: 0,
            skills: historical.current_skills().to_vec(),
            paid_sp: historical.current_skill_paid_sp(),
            starter: historical.live_starter().clone(),
            accepted: plan
                .accepted_candidate()
                .iter()
                .map(|&id| u32::from(id))
                .collect(),
            completed: historical.raw_completed_quests().to_vec(),
            historical,
            historical_bytes: terminal_bytes.to_vec(),
        })
    }
    fn canonical(
        &self,
        p: &ValidatedNativePinnedJob9QuestPayload,
    ) -> Result<Vec<u8>, NativePinnedJob9QuestCodecError> {
        use NativePinnedJob9QuestCodecError as E;
        if p.generation != self.generation {
            return Err(E::RulesMismatch);
        }
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&self.generation.get().to_le_bytes());
        b.extend_from_slice(&p.revision().to_le_bytes());
        b.extend_from_slice(
            &u32::try_from(p.historical_bytes().len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        b.extend_from_slice(p.historical_bytes());
        b.extend_from_slice(&p.quest_revision().to_le_bytes());
        b.push(p.live_progression().level());
        b.extend_from_slice(&p.live_progression().total_exp().to_le_bytes());
        b.extend_from_slice(&p.live_gold().to_le_bytes());
        b.extend_from_slice(&p.current_skill_paid_sp().to_le_bytes());
        b.push(u8::try_from(p.current_skills().len()).map_err(|_| E::UnsupportedState)?);
        for skill in p.current_skills() {
            b.extend_from_slice(&skill.id.to_le_bytes());
            b.extend([skill.rank, skill.slot]);
        }
        let starter = p.live_starter();
        b.extend_from_slice(&starter.scope().revision.to_le_bytes());
        b.extend_from_slice(&starter.next_instance().get().to_le_bytes());
        b.push(u8::try_from(starter.instances().len()).map_err(|_| E::UnsupportedState)?);
        for item in starter.instances() {
            b.extend_from_slice(&item.local_id.get().to_le_bytes());
            b.extend_from_slice(&item.item.get().to_le_bytes());
            let BirthEquipmentPosition::Worn(slot) = item.position else {
                return Err(E::UnsupportedState);
            };
            b.extend([slot.internal_slot(), item.quantity]);
            b.extend_from_slice(&item.current_durability.to_le_bytes());
            let attributes = match item.attributes {
                FreshStarterAttributes::NoExplicitRecords => 0,
            };
            b.extend([attributes, u8::from(item.locked)]);
        }
        b.extend_from_slice(&[0; 6]); // closed carried/material/empty-lock counts
        for quests in [p.raw_accepted_quests(), p.raw_completed_quests()] {
            b.extend_from_slice(
                &u16::try_from(quests.len())
                    .map_err(|_| E::UnsupportedState)?
                    .to_le_bytes(),
            );
            for quest in quests {
                b.extend_from_slice(&quest.to_le_bytes());
            }
        }
        b.push(u8::from(p.quest_ready()));
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        if b.len() > MAX_NATIVE_PINNED_JOB9_QUEST_BYTES {
            return Err(E::TooLarge);
        }
        Ok(b)
    }
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        revision: u64,
    ) -> Result<ValidatedNativePinnedJob9QuestPayload, NativePinnedJob9QuestCodecError> {
        use NativePinnedJob9QuestCodecError as E;
        if bytes.len() > MAX_NATIVE_PINNED_JOB9_QUEST_BYTES {
            return Err(E::TooLarge);
        }
        let end = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(end);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        let h = body.get(..HEADER).ok_or(E::Truncated)?;
        if &h[..4] != MAGIC {
            return Err(E::InvalidMagic);
        }
        if u16::from_le_bytes([h[4], h[5]]) != 1
            || u64::from_le_bytes(h[6..14].try_into().map_err(|_| E::Truncated)?)
                != self.generation.get()
        {
            return Err(E::RulesMismatch);
        }
        if revision != 25
            || u64::from_le_bytes(h[14..22].try_into().map_err(|_| E::Truncated)?) != revision
        {
            return Err(E::RevisionMismatch);
        }
        let len = usize::try_from(u32::from_le_bytes(
            h[22..26].try_into().map_err(|_| E::Truncated)?,
        ))
        .map_err(|_| E::TooLarge)?;
        if len > MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES {
            return Err(E::TooLarge);
        }
        let historical = body.get(HEADER..HEADER + len).ok_or(E::Truncated)?;
        let payload = self.candidate(historical, identity)?;
        if self.canonical(&payload)? != bytes {
            return Err(E::NonCanonicalPayload);
        }
        Ok(payload)
    }
    /// Pure first acceptance from exact current NPT1 bytes, not a commit.
    pub fn plan_first(
        &self,
        terminal_bytes: &[u8],
        before: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        quest: u16,
    ) -> Result<PendingNativeJob9QuestAcceptance, NativePinnedJob9QuestCodecError> {
        use NativePinnedJob9QuestCodecError as E;
        if quest != native_early_accept3145::QUEST {
            return Err(AcceptanceError::UnsupportedQuest.into());
        }
        let identity = before.identity();
        if (identity.realm, identity.owner, identity.id)
            != (selection.realm, selection.owner, selection.character)
        {
            return Err(E::WrongScope);
        }
        if before.revision() != selection.expected_role_revision {
            return Err(E::StaleRole);
        }
        let after = self.candidate(terminal_bytes, identity)?;
        if after.historical_terminal() != before {
            return Err(E::CurrentChanged);
        }
        let after_bytes = self.canonical(&after)?;
        if self.decode(&after_bytes, identity, 25)? != after {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativeJob9QuestAcceptance {
            before: before.clone(),
            before_bytes: terminal_bytes.to_vec(),
            selection,
            after,
            after_bytes,
        })
    }
    pub fn revalidate_first(
        &self,
        terminal_bytes: &[u8],
        before: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        quest: u16,
        pending: &PendingNativeJob9QuestAcceptance,
    ) -> Result<(), NativePinnedJob9QuestCodecError> {
        if &self.plan_first(terminal_bytes, before, selection, quest)? != pending {
            return Err(NativePinnedJob9QuestCodecError::CurrentChanged);
        }
        Ok(())
    }
    /// Only the actually supported early active state, unchanged before any
    /// ordinary dungeon entry/ready/hand-in. No second award/write proposal.
    pub fn verify_replay(
        &self,
        current_bytes: &[u8],
        current: &ValidatedNativePinnedJob9QuestPayload,
        selection: NativePinnedLiveSelection,
        quest: u16,
    ) -> Result<(), NativePinnedJob9QuestCodecError> {
        use NativePinnedJob9QuestCodecError as E;
        let identity = current.identity();
        if (identity.realm, identity.owner, identity.id)
            != (selection.realm, selection.owner, selection.character)
        {
            return Err(E::WrongScope);
        }
        if current.revision() != selection.expected_role_revision {
            return Err(E::StaleRole);
        }
        if self.decode(current_bytes, identity, current.revision())? != *current {
            return Err(E::CurrentChanged);
        }
        let scope = AcceptanceScope {
            owner: selection.owner,
            character: selection.character,
            revision: selection.expected_role_revision,
        };
        let trusted = TrustedAcceptanceSnapshot::new(
            scope,
            true,
            true,
            current.raw_accepted_quests(),
            current.raw_completed_quests(),
        )?;
        let plan = native_early_accept3145::plan(&trusted, scope, quest)?;
        if plan.changed() || plan.accepted_candidate() != [3145] {
            return Err(E::UnsupportedState);
        }
        Ok(())
    }
}
