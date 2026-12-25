//! C# ordinary early C31 response preparation, not a dispatch or commit layer.
//! The adapter must first obtain and re-read its actual typed outcome.
use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, MessageKey, QuestCommandReply,
    QuestRejectCode, WireError,
};

const FIRST_STORY_QUEST: u16 = 3145;
const QUEST_ZERO345: MessageKey = MessageKey {
    class: 0,
    opcode: 345,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyC31PartKind {
    /// Original newly accepted response prefix. Missing actual N342 and N21;
    /// this is not a publishable response bundle.
    IncompleteFirstAcceptance,
    /// Original same-active followup emits only its ACK in this closed scope.
    ActiveReplayAckOnly,
    /// Source-confirmed short/locked request Fail20 after actual rejection.
    KnownRejection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedEarlyC31Part {
    key: MessageKey,
    body: Vec<u8>,
}

impl PreparedEarlyC31Part {
    pub fn key(&self) -> MessageKey {
        self.key
    }

    pub fn body(&self) -> &[u8] {
        &self.body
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
        }];
        let kind = if committed_new {
            parts.push(PreparedEarlyC31Part {
                key: QUEST_ZERO345,
                body: vec![0; 20],
            });
            let active = ActiveQuest561::new(vec![ActiveQuest561Row {
                quest: FIRST_STORY_QUEST,
                progress: 1,
            }])?;
            parts.push(PreparedEarlyC31Part {
                key: ACTIVE_QUEST561_KEY,
                body: active.encode(),
            });
            EarlyC31PartKind::IncompleteFirstAcceptance
        } else {
            EarlyC31PartKind::ActiveReplayAckOnly
        };
        Ok(Self { kind, parts })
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
            }],
        })
    }
}
