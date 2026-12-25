//! C# ordinary early C31 response preparation, not a dispatch or commit layer.
//! The adapter must first obtain and re-read its actual typed outcome.
use crate::native_completed_quest342::{
    EffectiveCompletionSnapshot, RAW_N342_LENGTH, prepare_raw_completion342,
};
use dof100_domain::native_posttutorial_rewards::TownRewardScope;
use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, MessageKey,
    NATIVE_AVAILABLE_QUEST21_KEY, OrdinaryEntryQuestFacts, PreparedOrdinaryEntryQuestView,
    QuestCommandReply, QuestRejectCode, WireError,
};

const FIRST_STORY_QUEST: u16 = 3145;
const QUEST_ZERO345: MessageKey = MessageKey {
    class: 0,
    opcode: 345,
};
const QUEST_COMPLETED342: MessageKey = MessageKey {
    class: 0,
    opcode: 342,
};

// Exact actual C# empty-table N342 from run51766762222/job160034460412.
// Original decoded length 30004, flags [], SHA256:
// 916c214ddbaa48f23d3c0708133b8dbb33e8869d3a2f72fdd0d9b2aba6d8d25f.
// Only used after checking ALL raw table bytes, not a general compressor.
const ORIGINAL_EMPTY_ZLIB342: [u8; 55] = [
    0x78, 0x9c, 0xed, 0xc1, 0x31, 0x01, 0x00, 0x00, 0x0c, 0x02, 0x20, 0x23, 0x59, 0xce, 0xfe, 0x2b,
    0xb1, 0x13, 0xe8, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x90, 0x2f, 0x07, 0x03, 0xb7, 0x00, 0xa6,
];

/// Independent host observation of the COMPLETE original Available list,
/// including original activity/catalog/faction/policy conditions. It is
/// not derived from the role's level or raw accepted list.
/// Scope is descriptive here, not a selection lease or authorization.
#[derive(Clone, Copy, Debug)]
pub struct ObservedFirstC31Availability<'a> {
    pub scope: TownRewardScope,
    pub current_player: bool,
    pub complete_original_availability: bool,
    pub current_level: u8,
    pub available_ids: Option<&'a [u32]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyC31PartKind {
    /// Original newly accepted response prefix. Missing actual N342 and N21;
    /// this is not a publishable response bundle.
    IncompleteFirstAcceptance,
    /// All five observed original first-acceptance bodies, still not a
    /// network publication or authority to publish.
    CompleteFirstAcceptance,
    /// Original same-active followup emits only its ACK in this closed scope.
    ActiveReplayAckOnly,
    /// Source-confirmed short/locked request Fail20 after actual rejection.
    KnownRejection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedEarlyC31Part {
    key: MessageKey,
    body: Vec<u8>,
    compressed: bool,
}

impl PreparedEarlyC31Part {
    pub fn key(&self) -> MessageKey {
        self.key
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn compressed(&self) -> bool {
        self.compressed
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedEarlyC31Parts {
    kind: EarlyC31PartKind,
    parts: Vec<PreparedEarlyC31Part>,
}

impl PreparedEarlyC31Parts {
    pub fn kind(&self) -> EarlyC31PartKind {
        self.kind
    }

    pub fn parts(&self) -> &[PreparedEarlyC31Part] {
        &self.parts
    }

    /// Explicit known body projection, NOT evidence of a real commit.
    /// The caller must supply facts from its revalidated current role after
    /// the concrete repository operation; this helper never accepts a raw
    /// request as success or invokes any repository.
    pub fn from_observed_active_3145(
        committed_new: bool,
        raw_accepted: &[u32],
        raw_completed: &[u32],
        saved_wisdom_ready: bool,
    ) -> Result<Self, WireError> {
        if raw_accepted != [u32::from(FIRST_STORY_QUEST)]
            || !raw_completed.is_empty()
            || saved_wisdom_ready
        {
            return Err(WireError::InvalidBodyValue);
        }
        let ack = QuestCommandReply::Accepted31 {
            quest_id: FIRST_STORY_QUEST,
        };
        let mut parts = vec![PreparedEarlyC31Part {
            key: ack.key(),
            body: ack.encode()?,
            compressed: false,
        }];
        let kind = if committed_new {
            parts.push(PreparedEarlyC31Part {
                key: QUEST_ZERO345,
                body: vec![0; 20],
                compressed: false,
            });
            let active = ActiveQuest561::new(vec![ActiveQuest561Row {
                quest: FIRST_STORY_QUEST,
                progress: 1,
            }])?;
            parts.push(PreparedEarlyC31Part {
                key: ACTIVE_QUEST561_KEY,
                body: active.encode(),
                compressed: false,
            });
            EarlyC31PartKind::IncompleteFirstAcceptance
        } else {
            EarlyC31PartKind::ActiveReplayAckOnly
        };
        Ok(Self { kind, parts })
    }

    /// Complete only the captured original first acceptance, using an
    /// independently observed effective completion and availability scope.
    /// The actual repository wrapper must separately verify the current role.
    pub fn complete_first_acceptance(
        &self,
        expected: TownRewardScope,
        completion: EffectiveCompletionSnapshot<'_>,
        available: ObservedFirstC31Availability<'_>,
    ) -> Result<Self, WireError> {
        if self.kind != EarlyC31PartKind::IncompleteFirstAcceptance
            || completion.scope != expected
            || !completion.effective_completed.is_empty()
            || !completion.faction_answers.is_empty()
            || available.scope != expected
            || !available.current_player
            || !available.complete_original_availability
            || available.current_level != 2
            || available.available_ids != Some(&[u32::from(FIRST_STORY_QUEST)][..])
        {
            return Err(WireError::InvalidBodyValue);
        }
        let completed = prepare_raw_completion342(completion, expected)
            .map_err(|_| WireError::InvalidBodyValue)?;
        let table = completed.raw_table();
        if table.len() != RAW_N342_LENGTH
            || table[..4] != 30_000u32.to_le_bytes()
            || table[4..].iter().any(|&byte| byte != 0)
        {
            return Err(WireError::InvalidBodyValue);
        }
        let view = PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
            role_id: expected.character.get(),
            current_level: available.current_level,
            available_quest_ids: available.available_ids,
        }))?;
        let mut parts = self.parts.clone();
        parts.push(PreparedEarlyC31Part {
            key: QUEST_COMPLETED342,
            body: ORIGINAL_EMPTY_ZLIB342.to_vec(),
            compressed: true,
        });
        parts.push(PreparedEarlyC31Part {
            key: NATIVE_AVAILABLE_QUEST21_KEY,
            body: view.available_quest21().to_vec(),
            compressed: false,
        });
        Ok(Self {
            kind: EarlyC31PartKind::CompleteFirstAcceptance,
            parts,
        })
    }

    /// Body only after a separately confirmed actual source-known rejection.
    /// This does not interpret errors or an unknown commit as Fail20.
    pub fn from_observed_known_rejection() -> Result<Self, WireError> {
        let ack = QuestCommandReply::Rejected31(QuestRejectCode::Code20);
        Ok(Self {
            kind: EarlyC31PartKind::KnownRejection,
            parts: vec![PreparedEarlyC31Part {
                key: ack.key(),
                body: ack.encode()?,
                compressed: false,
            }],
        })
    }
}
