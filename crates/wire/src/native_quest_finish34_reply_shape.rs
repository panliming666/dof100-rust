//! Read-only ordinary early story/NPC ACK34 shapes, never a quest commitment.
use crate::{
    CheckedFrame, Direction, MessageKey, ObservedOrdinaryQuestFinish34, QUEST_FINISH34_REPLY_KEY,
    QuestFinish34Request, WireError,
};

/// Source-shaped outcome observation. A refusal has no quest id or commit
/// status. Ordinary success requires explicit expected receipt facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrdinaryQuestFinish34ReplyShape<'a> {
    Success {
        raw: &'a [u8],
        receipt_experience: u32,
    },
    Rejected7 {
        raw: &'a [u8],
    },
}

impl<'a> OrdinaryQuestFinish34ReplyShape<'a> {
    pub fn decode(
        request: QuestFinish34Request<'_>,
        observed: Option<ObservedOrdinaryQuestFinish34>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != QUEST_FINISH34_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if !matches!(request.quest_id(), 3145 | 4873) || request.effective_choice() != u16::MAX {
            return Err(WireError::InvalidBodyValue);
        }
        if body == [0, 7, 0] {
            // No request ID or state is asserted by these three bytes.
            if observed.is_some() {
                return Err(WireError::InvalidBodyValue);
            }
            return Ok(Self::Rejected7 { raw: body });
        }
        if body.len() != 11 {
            return Err(WireError::InvalidBodyLength);
        }
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let id = u16::from_le_bytes([body[1], body[2]]);
        let receipt_experience = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
        if body[0] != 1
            || id != request.quest_id()
            || id != observed.quest_id
            || request.effective_choice() != observed.effective_choice
            || receipt_experience != observed.receipt_experience
            || body[3] != 0
            || body[8..] != [0; 3]
            || !observed.committed
            || observed.expert_start_branch
            || observed.pet_evolution_branch
            || observed.grow_type_changed
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self::Success {
            raw: body,
            receipt_experience,
        })
    }

    pub fn raw(self) -> &'a [u8] {
        match self {
            Self::Success { raw, .. } | Self::Rejected7 { raw } => raw,
        }
    }

    pub fn inspect(
        request: QuestFinish34Request<'_>,
        observed: Option<ObservedOrdinaryQuestFinish34>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(request, observed, view.key(), view.body())
    }
}
