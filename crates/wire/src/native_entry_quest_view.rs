//! Source-exact ordinary entry N1370, N21 and N124 preparation.
//! These fields describe the same already observed current role and the
//! complete effective available-quest list. This is not selection, quest
//! acceptance, reward, authority, readiness or message publication.
use crate::{MAX_FRAME_LENGTH, MessageKey, SERVER_HEADER_LENGTH, WireError};

pub const NATIVE_STORY_DIGEST1370_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1370,
};
pub const NATIVE_AVAILABLE_QUEST21_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 21,
};
pub const NATIVE_SELECT_COMPLETE124_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 124,
};

// Resource guard, not a claim about the maximum original quest catalogue.
// Worst-case protobuf row: tag + 5-byte unsigned varint. Include both
// level fields, opcode, U32 payload length and server frame header.
const MAX_ROWS: usize = (MAX_FRAME_LENGTH - SERVER_HEADER_LENGTH - 4 - 6) / 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryEntryQuestFacts<'a> {
    pub role_id: u64,
    pub current_level: u8,
    /// Complete actual effective Available result, after original quest,
    /// activity, profession, faction and other conditions were evaluated.
    /// A known empty result is Some(&[]); absence is never an empty list.
    pub available_quest_ids: Option<&'a [u32]>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryEntryQuestView {
    story_digest1370: [u8; 4],
    available_quest21: Vec<u8>,
    select_complete124: [u8; 4],
}

fn append_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 128 {
        out.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

impl PreparedOrdinaryEntryQuestView {
    /// First closed ordinary view: current level1..100, native U16 role ID,
    /// complete positive unique available quest IDs in original sorted order.
    /// This codec never guesses which quests the character may accept.
    pub fn new(facts: Option<OrdinaryEntryQuestFacts<'_>>) -> Result<Self, WireError> {
        let facts = facts.ok_or(WireError::InvalidBodyValue)?;
        let ids = facts
            .available_quest_ids
            .ok_or(WireError::InvalidBodyValue)?;
        if facts.role_id == 0
            || facts.role_id > u64::from(u16::MAX)
            || !(1..=100).contains(&facts.current_level)
            || ids.first() == Some(&0)
            || ids.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(WireError::InvalidBodyValue);
        }
        if ids.len() > MAX_ROWS {
            return Err(WireError::InvalidBodyLength);
        }
        let level = u32::from(facts.current_level);
        let role = u32::try_from(facts.role_id).map_err(|_| WireError::InvalidBodyValue)?;
        // Packets.QuestList encodes the current level in BOTH fields. A
        // missing field3 makes the original client drop the manual packet.
        let mut payload = vec![8, 21, 16];
        append_varint(&mut payload, level);
        payload.push(24);
        append_varint(&mut payload, level);
        for &quest_id in ids {
            payload.push(32);
            append_varint(&mut payload, quest_id);
        }
        let len = u32::try_from(payload.len()).map_err(|_| WireError::InvalidBodyLength)?;
        let mut available_quest21 = len.to_le_bytes().to_vec();
        available_quest21.extend_from_slice(&payload);
        Ok(Self {
            story_digest1370: level.to_le_bytes(),
            available_quest21,
            select_complete124: role.to_le_bytes(),
        })
    }

    pub fn story_digest1370(&self) -> &[u8; 4] {
        &self.story_digest1370
    }

    pub fn available_quest21(&self) -> &[u8] {
        &self.available_quest21
    }

    /// Source-labelled "select-complete124" body only. Its existence does
    /// not prove the selected role is online or that initialization succeeded.
    pub fn select_complete124(&self) -> &[u8; 4] {
        &self.select_complete124
    }
}
