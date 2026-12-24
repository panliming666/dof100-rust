//! 原版 C305 开通账号金库及限定 N13/12 形状；不鉴权、不读取仓库、不发送数据。
use crate::{CheckedFrame, Direction, InventoryRow153, MessageKey, ROW_LENGTH, WireError};

pub const ACCOUNT_CARGO305_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 305,
};
pub const ACCOUNT_CARGO13_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 13,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargo305Request;
impl AccountCargo305Request {
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if !body.is_empty() {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self)
    }
    pub fn encode(self) -> [u8; 0] {
        []
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 305 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// 仅已明确的成功/拒绝体，未知事务结果不能映射为 Rejected。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargo305Reply {
    Accepted,
    Rejected,
}
impl AccountCargo305Reply {
    pub fn encode(self) -> &'static [u8] {
        match self {
            Self::Accepted => &[1],
            Self::Rejected => &[0, 20, 0],
        }
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        match body {
            [1] => Ok(Self::Accepted),
            [0, 20, 0] => Ok(Self::Rejected),
            [0, _, _] => Err(WireError::InvalidBodyValue),
            [0 | 1, ..] | [] => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != ACCOUNT_CARGO305_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}

/// 有明确完整内容的 N13/12 初始容量子集，不由容量推断内容。
/// 容量 0/1 是当前 Rust C305 唯一支持范围；其他已存在原版扩容不在本合同。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitialAccountCargo13 {
    capacity: u16,
    gold: u32,
    rows: Vec<InventoryRow153>,
}
impl InitialAccountCargo13 {
    pub fn new(capacity: u16, gold: u32, rows: Vec<InventoryRow153>) -> Result<Self, WireError> {
        if capacity > 1 {
            return Err(WireError::UnsupportedMessage);
        }
        if rows.len() > usize::from(capacity)
            || (capacity == 0 && gold != 0)
            || rows.iter().any(|r| {
                r.slot >= capacity || r.template <= 1 || r.template == u32::MAX || r.quantity == 0
            })
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            capacity,
            gold,
            rows,
        })
    }
    pub fn capacity(&self) -> u16 {
        self.capacity
    }
    pub fn gold(&self) -> u32 {
        self.gold
    }
    pub fn rows(&self) -> &[InventoryRow153] {
        &self.rows
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(9 + self.rows.len() * ROW_LENGTH);
        body.push(12);
        body.extend(self.capacity.to_le_bytes());
        body.extend(self.gold.to_le_bytes());
        body.extend((self.rows.len() as u16).to_le_bytes());
        for row in &self.rows {
            body.extend(row.encode());
        }
        body
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() < 9 {
            return Err(WireError::InvalidBodyLength);
        }
        if body[0] != 12 {
            return Err(WireError::UnsupportedMessage);
        }
        let capacity = u16::from_le_bytes([body[1], body[2]]);
        if capacity > 1 {
            return Err(WireError::UnsupportedMessage);
        }
        let gold = u32::from_le_bytes(body[3..7].try_into().expect("header length checked"));
        let count = usize::from(u16::from_le_bytes([body[7], body[8]]));
        if count > usize::from(capacity) {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 9 + count * ROW_LENGTH {
            return Err(WireError::InvalidBodyLength);
        }
        let rows = body[9..]
            .chunks_exact(ROW_LENGTH)
            .map(InventoryRow153::decode)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(capacity, gold, rows)
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != ACCOUNT_CARGO13_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}
