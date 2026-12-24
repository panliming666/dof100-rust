//! 原版 C25 mode1 材料制作限定 body codec；不执行交易、不发送网络数据。
use crate::{CheckedFrame, Direction, InventoryRow153, MessageKey, ROW_LENGTH, WireError};

pub const ROGER_PRODUCTION_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 25,
};
const MAX_DEBITS: usize = 57; // 最多56个材料格 + 最后金币。
const ROW_PREFIX: [u8; 3] = [0, 1, 0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Production25Request {
    pub recipe: u32,
    pub quantity: u16,
}
impl Production25Request {
    fn validate(self) -> Result<(), WireError> {
        if !matches!(self.recipe, 5057..=5085 | 5101 | 5102) || self.quantity == 0 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(())
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != 9 {
            return Err(WireError::InvalidBodyLength);
        }
        if body[4] != 1 || body[7..] != [0, 1] {
            return Err(WireError::InvalidBodyValue);
        }
        let result = Self {
            recipe: u32::from_le_bytes(body[..4].try_into().expect("exact length")),
            quantity: u16::from_le_bytes([body[5], body[6]]),
        };
        result.validate()?;
        Ok(result)
    }
    pub fn encode(self) -> Result<[u8; 9], WireError> {
        self.validate()?;
        let mut body = [0; 9];
        body[..4].copy_from_slice(&self.recipe.to_le_bytes());
        body[4] = 1;
        body[5..7].copy_from_slice(&self.quantity.to_le_bytes());
        body[8] = 1;
        Ok(body)
    }
    /// 已校验帧仍不是身份凭据，客户端 class 未固定。
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 25 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Production25Debit {
    pub slot: u16,
    pub quantity: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Production25Accepted {
    debits: Vec<Production25Debit>,
    reward: InventoryRow153,
}
impl Production25Accepted {
    pub fn new(debits: Vec<Production25Debit>, reward: InventoryRow153) -> Result<Self, WireError> {
        // 每个真实配方至少一种材料且金币为正。最后一行才可以为金币槽0。
        if !(2..=MAX_DEBITS).contains(&debits.len()) {
            return Err(WireError::InvalidBodyValue);
        }
        let (gold, sources) = debits.split_last().expect("at least two");
        if gold.slot != 0
            || sources.iter().any(|d| !(121..=176).contains(&d.slot))
            || sources.windows(2).any(|w| w[0].slot >= w[1].slot)
            || debits
                .iter()
                .any(|d| d.quantity == 0 || d.quantity > i32::MAX as u32)
            || !(121..=176).contains(&reward.slot)
            || !matches!(reward.template, 3134..=3141 | 3143..=3150 | 3152..=3155 | 3157..=3160 | 3168 | 3169 | 3172..=3174 | 3240 | 3241)
            || reward.quantity == 0
            || reward.quantity > u32::from(u16::MAX)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { debits, reward })
    }
    pub fn debits(&self) -> &[Production25Debit] {
        &self.debits
    }
    pub fn reward(&self) -> &InventoryRow153 {
        &self.reward
    }
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(2 + 7 * self.debits.len() + 3 + ROW_LENGTH);
        out.extend([1, self.debits.len() as u8]);
        for d in &self.debits {
            out.push(0);
            out.extend(d.slot.to_le_bytes());
            out.extend(d.quantity.to_le_bytes());
        }
        out.extend(ROW_PREFIX);
        out.extend(self.reward.encode());
        out
    }
    fn decode(body: &[u8]) -> Result<Self, WireError> {
        let n = usize::from(*body.get(1).ok_or(WireError::InvalidBodyLength)?);
        if !(2..=MAX_DEBITS).contains(&n) {
            return Err(WireError::InvalidBodyValue);
        }
        let at = 2 + 7 * n;
        if body.len() != at + 3 + ROW_LENGTH {
            return Err(WireError::InvalidBodyLength);
        }
        if body[at..at + 3] != ROW_PREFIX {
            return Err(WireError::InvalidBodyValue);
        }
        let mut debits = Vec::with_capacity(n);
        for row in body[2..at].chunks_exact(7) {
            if row[0] != 0 {
                return Err(WireError::InvalidBodyValue);
            }
            debits.push(Production25Debit {
                slot: u16::from_le_bytes([row[1], row[2]]),
                quantity: u32::from_le_bytes(row[3..].try_into().expect("exact row")),
            });
        }
        Self::new(debits, InventoryRow153::decode(&body[at + 3..])?)
    }
}

/// 结构化离线回包体；Rejected仅表示已经明确拒绝，不代表未知事务已回滚。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Production25Reply {
    Rejected,
    Accepted(Production25Accepted),
}
impl Production25Reply {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Rejected => vec![0, 1, 0],
            Self::Accepted(body) => body.encode(),
        }
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        match body.first() {
            Some(0) if body.len() == 3 && body == [0, 1, 0] => Ok(Self::Rejected),
            Some(0) if body.len() != 3 => Err(WireError::InvalidBodyLength),
            Some(1) => Production25Accepted::decode(body).map(Self::Accepted),
            None => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != ROGER_PRODUCTION_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}
