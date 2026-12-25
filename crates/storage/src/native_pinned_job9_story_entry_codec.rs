//! Closed NPQ2 same-role first paid story entry. No combat, real client,
//! selected-role authority, map loading, or reward. Current fatigue is only
//! in the role entry ledger, never a second balance in this payload.
use crate::{
    native_birth_codec::crc32,
    native_pinned_job9_quest_codec::{
        MAX_NATIVE_PINNED_JOB9_QUEST_BYTES, NativePinnedJob9QuestCodec,
        NativePinnedJob9QuestCodecError, ValidatedNativePinnedJob9QuestPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{FatigueDay, native_pinned_roster::NativePinnedRosterMember};
use std::num::NonZeroU64;

const HEADER: usize = 42;
pub const MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES: usize = MAX_NATIVE_PINNED_JOB9_QUEST_BYTES + 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeJob9StoryEntrance {
    pub selection: NativePinnedLiveSelection,
    pub day: FatigueDay,
    pub run: NonZeroU64,
    pub town: u16,
    pub area: u16,
    pub party_size: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9StoryEntryError {
    Quest(NativePinnedJob9QuestCodecError),
    WrongScope,
    WrongGate,
    WrongDay,
    WrongRequest,
    UnsupportedState,
    InvalidPayload,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9StoryEntryPayload {
    prior: ValidatedNativePinnedJob9QuestPayload,
    prior_bytes: Vec<u8>,
    day: FatigueDay,
    run: NonZeroU64,
}
impl ValidatedNativePinnedJob9StoryEntryPayload {
    pub fn quest(&self) -> &ValidatedNativePinnedJob9QuestPayload {
        &self.prior
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.prior.identity()
    }
    pub fn revision(&self) -> u64 {
        26
    }
    pub fn entry_revision(&self) -> u64 {
        1
    }
    pub fn day(&self) -> FatigueDay {
        self.day
    }
    pub fn run(&self) -> NonZeroU64 {
        self.run
    }
    pub fn dungeon(&self) -> u16 {
        3
    }
    pub fn difficulty(&self) -> u8 {
        0
    }
    pub fn maze(&self) -> u8 {
        1
    }
    pub fn first_map(&self) -> u32 {
        76121
    }
    pub fn first_cell(&self) -> (u8, u8) {
        (0, 1)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativeJob9StoryEntry {
    before_bytes: Vec<u8>,
    after: ValidatedNativePinnedJob9StoryEntryPayload,
    after_bytes: Vec<u8>,
}
impl PendingNativeJob9StoryEntry {
    pub fn before_bytes(&self) -> &[u8] {
        &self.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedJob9StoryEntryPayload {
        &self.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }
}

pub struct NativePinnedJob9StoryEntryCodec {
    generation: NonZeroU64,
    quest: NativePinnedJob9QuestCodec,
}
impl NativePinnedJob9StoryEntryCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9StoryEntryError> {
        Ok(Self {
            generation,
            quest: NativePinnedJob9QuestCodec::new(generation, profile_id)
                .map_err(NativePinnedJob9StoryEntryError::Quest)?,
        })
    }
    fn candidate(
        &self,
        prior: &[u8],
        identity: &NativePinnedRosterMember,
        day: FatigueDay,
        run: NonZeroU64,
    ) -> Result<ValidatedNativePinnedJob9StoryEntryPayload, NativePinnedJob9StoryEntryError> {
        use NativePinnedJob9StoryEntryError as E;
        let p = self.quest.decode(prior, identity, 25).map_err(E::Quest)?;
        if day != p.birth().profile().fatigue_day() {
            return Err(E::WrongDay);
        }
        if p.raw_accepted_quests() != [3145]
            || !p.raw_completed_quests().is_empty()
            || p.quest_ready()
            || p.live_progression().total_exp() != 1248
            || p.live_progression().level() != 2
            || p.live_gold() != 0
        {
            return Err(E::UnsupportedState);
        }
        Ok(ValidatedNativePinnedJob9StoryEntryPayload {
            prior: p,
            prior_bytes: prior.to_vec(),
            day,
            run,
        })
    }
    fn canonical(
        &self,
        p: &ValidatedNativePinnedJob9StoryEntryPayload,
    ) -> Result<Vec<u8>, NativePinnedJob9StoryEntryError> {
        use NativePinnedJob9StoryEntryError as E;
        let mut b = Vec::new();
        b.extend_from_slice(b"NPQ2");
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&self.generation.get().to_le_bytes());
        b.extend_from_slice(&p.revision().to_le_bytes());
        b.extend_from_slice(&p.day.ordinal().to_le_bytes());
        b.extend_from_slice(&p.run.get().to_le_bytes());
        b.extend_from_slice(
            &u32::try_from(p.prior_bytes.len())
                .map_err(|_| E::InvalidPayload)?
                .to_le_bytes(),
        );
        b.extend_from_slice(&p.prior_bytes);
        // Fixed admission route metadata, not a server map-loaded receipt.
        b.extend_from_slice(&[3, 0, 0, 1, 0, 1]);
        b.extend_from_slice(&76121u32.to_le_bytes());
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        if b.len() > MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES {
            return Err(E::InvalidPayload);
        }
        Ok(b)
    }
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        revision: u64,
    ) -> Result<ValidatedNativePinnedJob9StoryEntryPayload, NativePinnedJob9StoryEntryError> {
        use NativePinnedJob9StoryEntryError as E;
        if revision != 26
            || bytes.len() < HEADER + 14
            || bytes.len() > MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES
            || &bytes[..4] != b"NPQ2"
        {
            return Err(E::InvalidPayload);
        }
        let n =
            u32::from_le_bytes(bytes[38..42].try_into().map_err(|_| E::InvalidPayload)?) as usize;
        let end = HEADER.checked_add(n).ok_or(E::InvalidPayload)?;
        if end.checked_add(14) != Some(bytes.len()) {
            return Err(E::InvalidPayload);
        }
        let day = FatigueDay::from_ordinal(i64::from_le_bytes(
            bytes[22..30].try_into().map_err(|_| E::InvalidPayload)?,
        ));
        let run = NonZeroU64::new(u64::from_le_bytes(
            bytes[30..38].try_into().map_err(|_| E::InvalidPayload)?,
        ))
        .ok_or(E::InvalidPayload)?;
        let p = self.candidate(&bytes[HEADER..end], identity, day, run)?;
        if self.canonical(&p)? != bytes {
            return Err(E::InvalidPayload);
        }
        Ok(p)
    }
    pub fn plan_first(
        &self,
        before_bytes: &[u8],
        before: &ValidatedNativePinnedJob9QuestPayload,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
    ) -> Result<PendingNativeJob9StoryEntry, NativePinnedJob9StoryEntryError> {
        use NativePinnedJob9StoryEntryError as E;
        if (
            observed.selection.realm,
            observed.selection.owner,
            observed.selection.character,
            observed.selection.expected_role_revision,
        ) != (
            before.identity().realm,
            before.identity().owner,
            before.identity().id,
            before.revision(),
        ) {
            return Err(E::WrongScope);
        }
        if (observed.town, observed.area, observed.party_size) != (38, 2, 1) {
            return Err(E::WrongGate);
        }
        // This paid 3145 slice accepts only the exact original fixture:
        // dungeon LE u32 at offset 0, difficulty at offset 4, and 20 zero
        // opaque bytes. The former synthetic offset-2 U16 layout is not C16.
        // This is a closed request predicate, not a general wire parser.
        if body.len() != 25
            || body[..4] != 3u32.to_le_bytes()
            || body[4] != 0
            || body[5..].iter().any(|&byte| byte != 0)
        {
            return Err(E::WrongRequest);
        }
        let after = self.candidate(before_bytes, before.identity(), observed.day, observed.run)?;
        if after.quest() != before {
            return Err(E::UnsupportedState);
        }
        let after_bytes = self.canonical(&after)?;
        Ok(PendingNativeJob9StoryEntry {
            before_bytes: before_bytes.to_vec(),
            after,
            after_bytes,
        })
    }
}
