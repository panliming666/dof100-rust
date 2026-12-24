//! 原版金币绝对余额 N14 独立布局。不同于普通物品属性行。
use crate::{CheckedFrame, Direction, MessageKey, ROW_LENGTH, WireError};

pub const GOLD_WALLET14_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 14,
};
const BODY_LENGTH: usize = 3 + ROW_LENGTH;

/// C# GoldWallet14 显式创建全零156B，仅 rowCount[1]=1 和余额@9..13。
/// 金币来自原版非负 Int32 钱包；没有未证实的装备属性填充。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GoldWallet14 {
    total_gold: u32,
}

impl GoldWallet14 {
    pub fn new(total_gold: u32) -> Result<Self, WireError> {
        if total_gold > i32::MAX as u32 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { total_gold })
    }
    pub fn total_gold(self) -> u32 {
        self.total_gold
    }
    pub fn encode(self) -> [u8; BODY_LENGTH] {
        let mut body = [0; BODY_LENGTH];
        body[1] = 1;
        body[9..13].copy_from_slice(&self.total_gold.to_le_bytes());
        body
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != BODY_LENGTH {
            return Err(WireError::InvalidBodyLength);
        }
        if body[..9] != [0, 1, 0, 0, 0, 0, 0, 0, 0] || body[13..].iter().any(|&b| b != 0) {
            return Err(WireError::InvalidBodyValue);
        }
        Self::new(u32::from_le_bytes(
            body[9..13].try_into().expect("checked length"),
        ))
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != GOLD_WALLET14_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}
