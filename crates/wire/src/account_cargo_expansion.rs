//! 原版 C306 首次账号金库扩容的限定离线 body，不提供权限或网络。
use crate::{AccountCargo305Reply, CheckedFrame, Direction, MessageKey, WireError};

pub const ACCOUNT_CARGO306_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 306,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargo306Request;
impl AccountCargo306Request {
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
        if view.key().opcode != 306 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// 只表示明确原版 body，未知提交不可映射为拒绝或成功。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargo306Reply {
    Accepted,
    Rejected,
}
impl AccountCargo306Reply {
    pub fn encode(self) -> &'static [u8] {
        match self {
            Self::Accepted => AccountCargo305Reply::Accepted.encode(),
            Self::Rejected => AccountCargo305Reply::Rejected.encode(),
        }
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        match AccountCargo305Reply::decode(body)? {
            AccountCargo305Reply::Accepted => Ok(Self::Accepted),
            AccountCargo305Reply::Rejected => Ok(Self::Rejected),
        }
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != ACCOUNT_CARGO306_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.body())
    }
}
