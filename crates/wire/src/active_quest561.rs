//! 原版 N561 活动任务进度列表。进度值是原始 u32，不解释未知任务。
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const ACTIVE_QUEST561_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 561,
};
const ROW_BYTES: usize = 6;
const MAX_ROWS: usize = u16::MAX as usize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveQuest561Row {
    pub quest: u16,
    pub progress: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveQuest561 {
    rows: Vec<ActiveQuest561Row>,
}

impl ActiveQuest561 {
    /// 原版发送时按任务号排序。拒绝重复/零任务号，不伪造任何进度。
    pub fn new(mut rows: Vec<ActiveQuest561Row>) -> Result<Self, WireError> {
        if rows.len() > MAX_ROWS {
            return Err(WireError::InvalidBodyLength);
        }
        rows.sort_unstable_by_key(|row| row.quest);
        Self::validate_rows(&rows)?;
        Ok(Self { rows })
    }

    fn validate_rows(rows: &[ActiveQuest561Row]) -> Result<(), WireError> {
        if rows.first().is_some_and(|row| row.quest == 0)
            || rows.windows(2).any(|pair| pair[0].quest >= pair[1].quest)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(())
    }

    pub fn rows(&self) -> &[ActiveQuest561Row] {
        &self.rows
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(4 + ROW_BYTES * self.rows.len());
        body.extend((self.rows.len() as u32).to_le_bytes());
        for row in &self.rows {
            body.extend(row.quest.to_le_bytes());
            body.extend(row.progress.to_le_bytes());
        }
        body
    }

    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key != ACTIVE_QUEST561_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        let raw_count = body.get(..4).ok_or(WireError::InvalidBodyLength)?;
        let count = u32::from_le_bytes(raw_count.try_into().expect("fixed count")) as usize;
        if count > MAX_ROWS || body.len() != 4 + ROW_BYTES * count {
            return Err(WireError::InvalidBodyLength);
        }
        let rows = body[4..]
            .chunks_exact(ROW_BYTES)
            .map(|row| ActiveQuest561Row {
                quest: u16::from_le_bytes([row[0], row[1]]),
                progress: u32::from_le_bytes([row[2], row[3], row[4], row[5]]),
            })
            .collect::<Vec<_>>();
        Self::validate_rows(&rows)?;
        Ok(Self { rows })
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
