//! Original ordinary C34 request and narrow prepared completion body.
//! No quest eligibility, actual commit, reward application, authorization or
//! network sending. Special expert/pet/awakening/other replies unsupported.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const QUEST_FINISH34_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 34,
};

/// Original handler consumes the U16 quest ID at offset2 and only consumes
/// a U16 choice when at least six bytes exist. Other bytes are opaque.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestFinish34Request<'a> {
    prefix: [u8; 2],
    quest_id: u16,
    choice_field: Option<u16>,
    opaque_tail: &'a [u8],
}
impl<'a> QuestFinish34Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() < 4 {
            return Err(WireError::InvalidBodyLength);
        }
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        let (choice_field, tail) = if body.len() >= 6 {
            (Some(u16::from_le_bytes([body[4], body[5]])), &body[6..])
        } else {
            (None, &body[4..])
        };
        Ok(Self {
            prefix: [body[0], body[1]],
            quest_id: u16::from_le_bytes([body[2], body[3]]),
            choice_field,
            opaque_tail: tail,
        })
    }

    pub fn prefix(self) -> [u8; 2] {
        self.prefix
    }

    pub fn quest_id(self) -> u16 {
        self.quest_id
    }

    /// None means the choice bytes were absent, including the original
    /// five-byte request's opaque last byte. No invented partial choice.
    pub fn choice_field(self) -> Option<u16> {
        self.choice_field
    }

    /// Original handler's no-choice sentinel, not a chosen reward.
    pub fn effective_choice(self) -> u16 {
        self.choice_field.unwrap_or(u16::MAX)
    }

    pub fn opaque_tail(self) -> &'a [u8] {
        self.opaque_tail
    }

    /// Original shape roundtrip for offline inspection, not a client frame.
    pub fn encode(self) -> Vec<u8> {
        let mut body = self.prefix.to_vec();
        body.extend(self.quest_id.to_le_bytes());
        if let Some(choice) = self.choice_field {
            body.extend(choice.to_le_bytes());
        }
        body.extend(self.opaque_tail);
        body
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 34 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Explicit trusted-host projection of the original successful committed
/// regular quest result and exact request choice. This public descriptive
/// data is NOT a sealed repository receipt or proof of a real commitment.
/// Neither missing experience nor branch conditions may be defaulted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryQuestFinish34 {
    pub quest_id: u16,
    pub effective_choice: u16,
    /// Original result.Experience field, not a fresh award calculation or
    /// necessarily the amount applied to a level-capped character.
    pub receipt_experience: u32,
    pub committed: bool,
    pub expert_start_branch: bool,
    pub pet_evolution_branch: bool,
    pub grow_type_changed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryQuestFinish34Body {
    body: [u8; 11],
}
impl PreparedOrdinaryQuestFinish34Body {
    /// Original ordinary no-special-tail completion shape, only after the
    /// host supplies exact observed receipt facts for this request. No
    /// generic quest success or any special branch is inferred.
    pub fn new(
        request: QuestFinish34Request<'_>,
        observed: Option<ObservedOrdinaryQuestFinish34>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        if !observed.committed
            || observed.quest_id == 0
            || request.quest_id() != observed.quest_id
            || request.effective_choice() != observed.effective_choice
            || observed.expert_start_branch
            || observed.pet_evolution_branch
            || observed.grow_type_changed
        {
            return Err(WireError::InvalidBodyValue);
        }
        let mut body = [0; 11];
        body[0] = 1;
        body[1..3].copy_from_slice(&observed.quest_id.to_le_bytes());
        body[4..8].copy_from_slice(&observed.receipt_experience.to_le_bytes());
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; 11] {
        &self.body
    }

    pub fn encode_body(&self) -> [u8; 11] {
        self.body
    }
}

/// Source-confirmed ordinary refusal shape only. The caller must separately
/// establish actual rejection; an unknown commit cannot be mapped to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestFinish34Refusal {
    Rejected7,
}
impl QuestFinish34Refusal {
    pub fn encode_body(self) -> [u8; 3] {
        match self {
            Self::Rejected7 => [0, 7, 0],
        }
    }
}
