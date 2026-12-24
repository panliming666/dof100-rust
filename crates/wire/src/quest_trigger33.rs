//! 原版 C33 普通请求与进度回复的离线形状；不解释触发尾部或授予权限。
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const QUEST_TRIGGER33_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 33,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestTrigger33Request {
    quest_id: u16,
    opaque: [u8; 2],
    optional_opaque: Option<u8>,
}

impl QuestTrigger33Request {
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if !matches!(body.len(), 6 | 7) {
            return Err(WireError::InvalidBodyLength);
        }
        if body[..2] != [33, 0] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            quest_id: u16::from_le_bytes([body[2], body[3]]),
            opaque: [body[4], body[5]],
            optional_opaque: body.get(6).copied(),
        })
    }

    pub fn quest_id(self) -> u16 {
        self.quest_id
    }

    /// 原样往返，不生成客户端帧，也不解释这些字段。
    pub fn encode(self) -> Vec<u8> {
        let mut body = vec![33, 0];
        body.extend(self.quest_id.to_le_bytes());
        body.extend(self.opaque);
        body.extend(self.optional_opaque);
        body
    }

    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 33 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestTrigger33Reply {
    Progress { quest_id: u16, progress: u32 },
    Rejected7,
}

impl QuestTrigger33Reply {
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key != QUEST_TRIGGER33_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        match body {
            [0, 7, 0] => Ok(Self::Rejected7),
            [1, q0, q1, p0, p1, p2, p3] => Ok(Self::Progress {
                quest_id: u16::from_le_bytes([*q0, *q1]),
                progress: u32::from_le_bytes([*p0, *p1, *p2, *p3]),
            }),
            _ if !matches!(body.len(), 3 | 7) => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }

    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Progress { quest_id, progress } => {
                let mut body = vec![1];
                body.extend(quest_id.to_le_bytes());
                body.extend(progress.to_le_bytes());
                body
            }
            Self::Rejected7 => vec![0, 7, 0],
        }
    }

    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.key(), view.body())
    }
}
