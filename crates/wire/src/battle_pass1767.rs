//! 原版 C1767 任务经验请求及回显形状；不证明到访、账号或任务完成。
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const BATTLE_PASS1767_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 1767,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePass1767Intent {
    ShopVisit {
        mission_id: u16,
        visit_count: i32,
    },
    ClaimXp {
        mission_id: u16,
        category: u8,
        index: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePass1767Payload {
    bytes: [u8; 16],
    intent: BattlePass1767Intent,
}

impl BattlePass1767Payload {
    pub fn decode(bytes: [u8; 16]) -> Result<Self, WireError> {
        if bytes[11..] != [0; 5] {
            return Err(WireError::InvalidBodyValue);
        }
        let mission_id = u16::from_le_bytes([bytes[1], bytes[2]]);
        let a = i32::from_le_bytes(bytes[3..7].try_into().expect("fixed field"));
        let b = i32::from_le_bytes(bytes[7..11].try_into().expect("fixed field"));
        let index_limit = if a == 2 { 32 } else { 6 };
        let intent = match bytes[0] {
            0 if mission_id == 2 && a > 0 && b == 0 => BattlePass1767Intent::ShopVisit {
                mission_id,
                visit_count: a,
            },
            1 if (0..=2).contains(&a) && (0..index_limit).contains(&b) => {
                BattlePass1767Intent::ClaimXp {
                    mission_id,
                    category: a as u8,
                    index: b as u8,
                }
            }
            _ => return Err(WireError::InvalidBodyValue),
        };
        Ok(Self { bytes, intent })
    }

    pub fn bytes(self) -> [u8; 16] {
        self.bytes
    }

    pub fn intent(self) -> BattlePass1767Intent {
        self.intent
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePass1767Request {
    opaque_prefix: [u8; 13],
    payload: BattlePass1767Payload,
}

impl BattlePass1767Request {
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != 29 {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self {
            opaque_prefix: body[..13].try_into().expect("fixed prefix"),
            payload: BattlePass1767Payload::decode(body[13..].try_into().expect("fixed payload"))?,
        })
    }

    pub fn payload(self) -> BattlePass1767Payload {
        self.payload
    }

    pub fn encode(self) -> [u8; 29] {
        let mut body = [0; 29];
        body[..13].copy_from_slice(&self.opaque_prefix);
        body[13..].copy_from_slice(&self.payload.bytes());
        body
    }

    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 1767 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePass1767Reply {
    Accepted(BattlePass1767Payload),
    Rejected20,
}

impl BattlePass1767Reply {
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key != BATTLE_PASS1767_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if body == [0, 20, 0] {
            return Ok(Self::Rejected20);
        }
        if body.len() != 17 {
            return Err(if body.len() == 3 {
                WireError::InvalidBodyValue
            } else {
                WireError::InvalidBodyLength
            });
        }
        if body[0] != 1 {
            return Err(WireError::InvalidBodyValue);
        }
        BattlePass1767Payload::decode(body[1..].try_into().expect("fixed payload"))
            .map(Self::Accepted)
    }

    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Accepted(payload) => {
                let mut body = vec![1];
                body.extend(payload.bytes());
                body
            }
            Self::Rejected20 => vec![0, 20, 0],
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
