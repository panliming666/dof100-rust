//! 已证原版普通赛丽亚 C21 body 形状。没有执行、提交凭据、实际客户端或网络。
use crate::{CheckedFrame, Direction, InventoryRow153, MessageKey, ROW_LENGTH, WireError};

pub const SERIA21_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 21,
};
const REQUEST_LEN: usize = 17;
const REPLY_LEN: usize = 1 + 16 + ROW_LENGTH + 1;

fn stack_limit(item: u32) -> Option<u32> {
    match item {
        3033..=3036 | 1106..=1108 | 1112..=1114 => Some(i32::MAX as u32),
        2680313 | 2680314 | 2680328 | 2680329 => Some(1000),
        400330062 => Some(1),
        _ => None,
    }
}

fn legal_slot(item: u32, slot: u16) -> bool {
    match item {
        3033..=3036 => u32::from(slot) == item - 3033 + 363,
        1106..=1108 | 1112..=1114 => (65..=120).contains(&slot) || (3..=8).contains(&slot),
        2680313 | 2680314 | 2680328 | 2680329 => (121..=176).contains(&slot),
        400330062 => (9..=64).contains(&slot),
        _ => false,
    }
}

/// 仅普通 NPC2/shop15 的15商品，省略固定且不可改写的 NPC、shop、尾字节。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Seria21Request {
    pub item: u32,
    pub quantity: u32,
}

impl Seria21Request {
    fn validate(self) -> Result<(), WireError> {
        if self.quantity == 0
            || self.quantity > u32::from(u16::MAX)
            || stack_limit(self.item).is_none_or(|cap| self.quantity > cap)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(())
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != REQUEST_LEN {
            return Err(WireError::InvalidBodyLength);
        }
        if body[8..12] != 15u32.to_le_bytes()
            || body[12..16] != 2u32.to_le_bytes()
            || body[16] != 0
        {
            return Err(WireError::InvalidBodyValue);
        }
        let result = Self {
            item: u32::from_le_bytes(body[..4].try_into().expect("checked length")),
            quantity: u32::from_le_bytes(body[4..8].try_into().expect("checked length")),
        };
        result.validate()?;
        Ok(result)
    }
    pub fn encode(self) -> Result<[u8; REQUEST_LEN], WireError> {
        self.validate()?;
        let mut body = [0; REQUEST_LEN];
        body[..4].copy_from_slice(&self.item.to_le_bytes());
        body[4..8].copy_from_slice(&self.quantity.to_le_bytes());
        body[8..12].copy_from_slice(&15u32.to_le_bytes());
        body[12..16].copy_from_slice(&2u32.to_le_bytes());
        Ok(body)
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 21 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// 纯结构化 body。gold/cera 和 reward 属性显式提供，不能由模板或支付金额猜测。
/// 这里 reward.quantity 为实际购买后的总栈数量，与 C25 制作 delta 不同。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seria21Accepted {
    gold: u32,
    cera: u32,
    reward: InventoryRow153,
}
impl Seria21Accepted {
    pub fn new(gold: u32, cera: u32, reward: InventoryRow153) -> Result<Self, WireError> {
        if gold > i32::MAX as u32
            || cera > i32::MAX as u32
            || reward.quantity == 0
            || stack_limit(reward.template).is_none_or(|cap| reward.quantity > cap)
            || !legal_slot(reward.template, reward.slot)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { gold, cera, reward })
    }
    pub fn gold(&self) -> u32 {
        self.gold
    }
    pub fn cera(&self) -> u32 {
        self.cera
    }
    pub fn reward(&self) -> &InventoryRow153 {
        &self.reward
    }
    fn encode(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(REPLY_LEN);
        body.push(1);
        body.extend(self.gold.to_le_bytes());
        body.extend([0; 8]);
        body.extend(self.cera.to_le_bytes());
        body.extend(self.reward.encode());
        body.push(0);
        body
    }
    fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != REPLY_LEN {
            return Err(WireError::InvalidBodyLength);
        }
        if body[5..13] != [0; 8] || body[REPLY_LEN - 1] != 0 {
            return Err(WireError::InvalidBodyValue);
        }
        Self::new(
            u32::from_le_bytes(body[1..5].try_into().expect("checked length")),
            u32::from_le_bytes(body[13..17].try_into().expect("checked length")),
            InventoryRow153::decode(&body[17..REPLY_LEN - 1])?,
        )
    }
}

/// 仅明确失败/成功布局，未知提交不可映射为拒绝或成功。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Seria21Reply {
    Rejected,
    Accepted(Seria21Accepted),
}
impl Seria21Reply {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Rejected => vec![0, 4, 0],
            Self::Accepted(body) => body.encode(),
        }
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        match body.first() {
            Some(0) if body == [0, 4, 0] => Ok(Self::Rejected),
            Some(0) if body.len() != 3 => Err(WireError::InvalidBodyLength),
            Some(1) => Seria21Accepted::decode(body).map(Self::Accepted),
            None => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != SERIA21_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}
