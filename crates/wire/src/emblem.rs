//! 已证 C907/C908 原版徽章镶嵌/开孔 body 的离线形状。
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const EMBLEM907: u16 = 907;
pub const EMBLEM908: u16 = 908;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Emblem907Entry {
    pub source_slot: u16,
    /// 原始模板 code，不是独立装备实例。
    pub source_item: u32,
    /// 原样保留，未通用解释孔色、合法孔位或资格。
    pub socket: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EmblemRequest {
    Embed907 {
        target_slot: u16,
        target_item: u32,
        entries: Vec<Emblem907Entry>,
    },
    Open908 {
        target_slot: u16,
        target_item: u32,
        tool_slot: u16,
    },
}

fn read_u16(body: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([body[at], body[at + 1]])
}
fn read_u32(body: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(body[at..at + 4].try_into().expect("checked length"))
}

impl EmblemRequest {
    pub fn opcode(&self) -> u16 {
        match self {
            Self::Embed907 { .. } => EMBLEM907,
            Self::Open908 { .. } => EMBLEM908,
        }
    }
    pub fn decode(opcode: u16, body: &[u8]) -> Result<Self, WireError> {
        match opcode {
            EMBLEM908 => {
                if body.len() != 8 {
                    return Err(WireError::InvalidBodyLength);
                }
                Ok(Self::Open908 {
                    target_slot: read_u16(body, 0),
                    target_item: read_u32(body, 2),
                    tool_slot: read_u16(body, 6),
                })
            }
            EMBLEM907 => {
                let count = usize::from(*body.get(6).ok_or(WireError::InvalidBodyLength)?);
                if !(1..=2).contains(&count) {
                    return Err(WireError::InvalidBodyValue);
                }
                if body.len() != 7 + count * 7 {
                    return Err(WireError::InvalidBodyLength);
                }
                let entries = body[7..]
                    .chunks_exact(7)
                    .map(|entry| Emblem907Entry {
                        source_slot: read_u16(entry, 0),
                        source_item: read_u32(entry, 2),
                        socket: entry[6],
                    })
                    .collect();
                Ok(Self::Embed907 {
                    target_slot: read_u16(body, 0),
                    target_item: read_u32(body, 2),
                    entries,
                })
            }
            _ => Err(WireError::UnsupportedMessage),
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        let mut body = Vec::new();
        match self {
            Self::Open908 {
                target_slot,
                target_item,
                tool_slot,
            } => {
                body.extend(target_slot.to_le_bytes());
                body.extend(target_item.to_le_bytes());
                body.extend(tool_slot.to_le_bytes());
            }
            Self::Embed907 {
                target_slot,
                target_item,
                entries,
            } => {
                if !(1..=2).contains(&entries.len()) {
                    return Err(WireError::InvalidBodyValue);
                }
                body.extend(target_slot.to_le_bytes());
                body.extend(target_item.to_le_bytes());
                body.push(entries.len() as u8);
                for entry in entries {
                    body.extend(entry.source_slot.to_le_bytes());
                    body.extend(entry.source_item.to_le_bytes());
                    body.push(entry.socket);
                }
            }
        }
        Ok(body)
    }
    /// 已校验帧不等于业务授权，客户端 class 未固定。
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        Self::decode(view.key().opcode, view.body())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Emblem907Remaining {
    pub source_slot: u16,
    /// 已提交后的绝对数量，不是消耗差额；0合法。
    pub remaining: u32,
}

/// 纯回包形状。即使成功body可解码，也不是仓储提交证明。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EmblemReply {
    Rejected907,
    Rejected908,
    Embedded907 { remaining: Vec<Emblem907Remaining> },
    Opened908 { target_slot: u16, tool_slot: u16 },
}
impl EmblemReply {
    pub fn key(&self) -> MessageKey {
        MessageKey {
            class: 1,
            opcode: match self {
                Self::Rejected907 | Self::Embedded907 { .. } => EMBLEM907,
                Self::Rejected908 | Self::Opened908 { .. } => EMBLEM908,
            },
        }
    }
    fn validate_remaining(rows: &[Emblem907Remaining]) -> Result<(), WireError> {
        if !(1..=2).contains(&rows.len())
            || (rows.len() == 2 && rows[0].source_slot == rows[1].source_slot)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(())
    }
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key.class != 1 || !matches!(key.opcode, EMBLEM907 | EMBLEM908) {
            return Err(WireError::UnsupportedMessage);
        }
        match body.first() {
            Some(0) if body == [0, 1, 0] => Ok(if key.opcode == EMBLEM907 {
                Self::Rejected907
            } else {
                Self::Rejected908
            }),
            Some(0) if body.len() != 3 => Err(WireError::InvalidBodyLength),
            Some(1) if key.opcode == EMBLEM908 => {
                if body.len() != 5 {
                    return Err(WireError::InvalidBodyLength);
                }
                Ok(Self::Opened908 {
                    target_slot: read_u16(body, 1),
                    tool_slot: read_u16(body, 3),
                })
            }
            Some(1) => {
                let count = usize::from(*body.get(1).ok_or(WireError::InvalidBodyLength)?);
                if !(1..=2).contains(&count) {
                    return Err(WireError::InvalidBodyValue);
                }
                if body.len() != 2 + count * 6 {
                    return Err(WireError::InvalidBodyLength);
                }
                let remaining = body[2..]
                    .chunks_exact(6)
                    .map(|entry| Emblem907Remaining {
                        source_slot: read_u16(entry, 0),
                        remaining: read_u32(entry, 2),
                    })
                    .collect::<Vec<_>>();
                Self::validate_remaining(&remaining)?;
                Ok(Self::Embedded907 { remaining })
            }
            None => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        match self {
            Self::Rejected907 | Self::Rejected908 => Ok(vec![0, 1, 0]),
            Self::Opened908 {
                target_slot,
                tool_slot,
            } => {
                let mut body = vec![1];
                body.extend(target_slot.to_le_bytes());
                body.extend(tool_slot.to_le_bytes());
                Ok(body)
            }
            Self::Embedded907 { remaining } => {
                Self::validate_remaining(remaining)?;
                let mut body = vec![1, remaining.len() as u8];
                for entry in remaining {
                    body.extend(entry.source_slot.to_le_bytes());
                    body.extend(entry.remaining.to_le_bytes());
                }
                Ok(body)
            }
        }
    }
    /// 可验证原请求和成功body的回显来源一致性；不判断库存、装备孔、资格或提交。
    pub fn matches_request(&self, request: &EmblemRequest) -> bool {
        match (self, request) {
            (
                Self::Opened908 {
                    target_slot,
                    tool_slot,
                },
                EmblemRequest::Open908 {
                    target_slot: target,
                    tool_slot: tool,
                    ..
                },
            ) => target_slot == target && tool_slot == tool,
            (Self::Embedded907 { remaining }, EmblemRequest::Embed907 { entries, .. }) => {
                if !(1..=2).contains(&entries.len()) || Self::validate_remaining(remaining).is_err()
                {
                    return false;
                }
                let mut sources = Vec::new();
                for entry in entries {
                    if !sources.contains(&entry.source_slot) {
                        sources.push(entry.source_slot);
                    }
                }
                sources
                    .iter()
                    .copied()
                    .eq(remaining.iter().map(|r| r.source_slot))
            }
            // 明确失败体只含 opcode，无来源回显。
            (Self::Rejected907, EmblemRequest::Embed907 { .. })
            | (Self::Rejected908, EmblemRequest::Open908 { .. }) => true,
            _ => false,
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
