//! Source-observed early post-C34 quest snapshot preparation.
//! No hand-in, reward, role write, authorization, dispatch or ACK34.
use crate::native_completed_quest342::{
    EffectiveCompletionSnapshot, RAW_N342_LENGTH, prepare_raw_completion342,
};
use dof100_domain::native_posttutorial_rewards::TownRewardScope;
use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, MessageKey, NATIVE_AVAILABLE_QUEST21_KEY,
    OrdinaryEntryQuestFacts, PreparedOrdinaryEntryQuestView, WireError,
};

const COMPLETED342_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 342,
};

// Exact compressed bodies from the original C# run51766762222/job160034460412.
// Each is usable only for the fully checked specific raw table; not a compressor.
const ORIGINAL_AFTER_3145_ZLIB: [u8; 60] = [
    0x78, 0x9c, 0xed, 0xd0, 0x31, 0x01, 0x00, 0x00, 0x08, 0x03, 0xa0, 0xd9, 0xc8, 0x72, 0xf6, 0xb7,
    0x80, 0x8f, 0x3f, 0x44, 0xa0, 0x27, 0x00, 0x00, 0x00, 0x7f, 0x25, 0x0d, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0xc8, 0x69, 0x01, 0x6c, 0x9e, 0x00, 0xa7,
];
const ORIGINAL_AFTER_4873_ZLIB: [u8; 65] = [
    0x78, 0x9c, 0xed, 0xd5, 0x31, 0x0d, 0x00, 0x00, 0x08, 0xc0, 0x30, 0x70, 0x84, 0x39, 0xfc, 0xa3,
    0x81, 0x87, 0x84, 0xa4, 0x95, 0xb0, 0x67, 0xd5, 0x01, 0x00, 0x00, 0xb0, 0x97, 0xa2, 0x01, 0xf0,
    0x90, 0x7f, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc4, 0x85, 0x01, 0xce, 0xc5, 0x00,
    0xa8,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyCompletedQuestSnapshotKind {
    After3145,
    After4873,
}

/// Descriptive independently observed post-hand-in state, not a committed
/// role or actual hand-in receipt. Available must be the complete effective
/// original catalog result with all source guards already evaluated;
/// it is not inferred from these fixed examples or the role level.
#[derive(Clone, Copy, Debug)]
pub struct ObservedEarlyCompletedQuestState<'a> {
    pub scope: TownRewardScope,
    pub current_player: bool,
    pub tutorial_finished: bool,
    pub level: u8,
    pub job: u8,
    pub growth: u8,
    pub complete_accepted_observation: bool,
    pub raw_accepted: &'a [u32],
    pub effective_accepted: &'a [u32],
    pub raw_completed: &'a [u32],
    pub complete_original_availability: bool,
    pub available_ids: Option<&'a [u32]>,
}

/// The three observed snapshot bodies in original occurrence order, not a
/// full C34 response or publication permission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedEarlyCompletedQuestSnapshot {
    scope: TownRewardScope,
    kind: EarlyCompletedQuestSnapshotKind,
    active561: Vec<u8>,
    compressed342: &'static [u8],
    available21: Vec<u8>,
}

impl PreparedEarlyCompletedQuestSnapshot {
    pub fn new(
        expected: TownRewardScope,
        role: ObservedEarlyCompletedQuestState<'_>,
        completion: EffectiveCompletionSnapshot<'_>,
    ) -> Result<Self, WireError> {
        if role.scope != expected
            || completion.scope != expected
            || !role.current_player
            || !role.tutorial_finished
            || (role.level, role.job, role.growth) != (6, 9, 0)
            || !role.complete_accepted_observation
            || !role.raw_accepted.is_empty()
            || !role.effective_accepted.is_empty()
            || !role.complete_original_availability
            || !completion.faction_answers.is_empty()
        {
            return Err(WireError::InvalidBodyValue);
        }
        if role.raw_completed != completion.effective_completed {
            return Err(WireError::InvalidBodyValue);
        }
        let (kind, compressed342, expected_available): (_, &'static [u8], &[u32]) =
            match role.raw_completed {
                [3145] => (
                    EarlyCompletedQuestSnapshotKind::After3145,
                    &ORIGINAL_AFTER_3145_ZLIB,
                    &[4873],
                ),
                [3145, 4873] => (
                    EarlyCompletedQuestSnapshotKind::After4873,
                    &ORIGINAL_AFTER_4873_ZLIB,
                    &[3146],
                ),
                _ => return Err(WireError::InvalidBodyValue),
            };
        if role.available_ids != Some(expected_available) {
            return Err(WireError::InvalidBodyValue);
        }
        let completed = prepare_raw_completion342(completion, expected)
            .map_err(|_| WireError::InvalidBodyValue)?;
        let table = completed.raw_table();
        if table.len() != RAW_N342_LENGTH
            || table[..4] != 30_000u32.to_le_bytes()
            || table[4..]
                .iter()
                .enumerate()
                .any(|(id, &flag)| flag != u8::from(role.raw_completed.contains(&(id as u32))))
        {
            return Err(WireError::InvalidBodyValue);
        }
        let active561 = ActiveQuest561::new(Vec::new())?.encode();
        let view = PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
            role_id: expected.character.get(),
            current_level: role.level,
            available_quest_ids: role.available_ids,
        }))?;
        Ok(Self {
            scope: expected,
            kind,
            active561,
            compressed342,
            available21: view.available_quest21().to_vec(),
        })
    }

    pub fn scope(&self) -> TownRewardScope {
        self.scope
    }

    pub fn kind(&self) -> EarlyCompletedQuestSnapshotKind {
        self.kind
    }

    /// (source message key, original compression flag, body), read-only.
    /// The actual C34 handler has earlier inventory/XP/ACK and later
    /// adventure state messages; this is only its known quest snapshot.
    pub fn ordered_parts(&self) -> [(MessageKey, bool, &[u8]); 3] {
        [
            (ACTIVE_QUEST561_KEY, false, &self.active561),
            (COMPLETED342_KEY, true, self.compressed342),
            (NATIVE_AVAILABLE_QUEST21_KEY, false, &self.available21),
        ]
    }
}
