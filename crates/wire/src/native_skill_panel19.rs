//! Ordinary N19 skill panel body preparation, not a skill mutation.
//! The host must supply the actual current full display skill projection,
//! current SP/TP and the complete custom command observation. No birth
//! defaults, training, grants, authorization or message publication.
use crate::{MessageKey, WireError};

pub const NATIVE_SKILL_PANEL19_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 19,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSkillPanel19Row {
    pub slot: u8,
    pub skill: u16,
    pub rank: u8,
}

/// Explicit observations, not an authoritative current role receipt.
/// Only known-empty custom command state belongs to this first closed codec.
/// The host must provide actual DisplaySkills rows in increasing slot order,
/// including fixed/retained display rows, rather than a partial learned list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinarySkillPanel19Facts<'a> {
    pub available_sp: u32,
    pub available_tp: u32,
    pub display_rows: &'a [NativeSkillPanel19Row],
    pub observed_custom_commands: Option<&'a [(u16, &'a [u8])]>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinarySkillPanel19 {
    body: Vec<u8>,
}

fn append_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 128 {
        out.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

fn append_message(out: &mut Vec<u8>, tag: u8, bytes: &[u8]) -> Result<(), WireError> {
    out.push(tag);
    append_varint(
        out,
        u32::try_from(bytes.len()).map_err(|_| WireError::InvalidBodyLength)?,
    );
    out.extend_from_slice(bytes);
    Ok(())
}

impl PreparedOrdinarySkillPanel19 {
    /// Source-exact protobuf shape, with two identical style messages.
    /// The closed ordinary skill projection uses the existing native field
    /// widths (slot0..254, nonzero U16 skill ID and U8 rank), unique IDs
    /// and strictly increasing slots. Unknown/custom command state is
    /// unsupported; nothing is silently erased, sorted or substituted.
    pub fn new(facts: Option<OrdinarySkillPanel19Facts<'_>>) -> Result<Self, WireError> {
        let facts = facts.ok_or(WireError::InvalidBodyValue)?;
        let commands = facts
            .observed_custom_commands
            .ok_or(WireError::InvalidBodyValue)?;
        if !commands.is_empty()
            || facts.available_sp > i32::MAX as u32
            || facts.available_tp > i32::MAX as u32
            || facts.display_rows.is_empty()
            || facts.display_rows.len() > 255
        {
            return Err(WireError::InvalidBodyValue);
        }
        let mut style = Vec::new();
        style.push(8);
        append_varint(&mut style, facts.available_sp);
        style.push(16);
        append_varint(&mut style, facts.available_tp);
        let mut previous_slot = None;
        for (index, row) in facts.display_rows.iter().enumerate() {
            if row.slot == 255
                || row.skill == 0
                || row.rank == 0
                || previous_slot.is_some_and(|slot| slot >= row.slot)
                || facts.display_rows[..index]
                    .iter()
                    .any(|previous| previous.skill == row.skill)
            {
                return Err(WireError::InvalidBodyValue);
            }
            previous_slot = Some(row.slot);
            let mut skill = vec![8];
            append_varint(&mut skill, u32::from(row.slot));
            skill.push(16);
            append_varint(&mut skill, u32::from(row.skill));
            skill.push(24);
            append_varint(&mut skill, u32::from(row.rank));
            append_message(&mut style, 26, &skill)?;
        }
        // Packets.BuildSkillInfo: opcode field, then the same complete style
        // twice, rather than omitting the second native style pointer.
        let mut panel = vec![8, 19];
        append_message(&mut panel, 18, &style)?;
        append_message(&mut panel, 18, &style)?;
        let len = u32::try_from(panel.len()).map_err(|_| WireError::InvalidBodyLength)?;
        let mut body = len.to_le_bytes().to_vec();
        body.extend_from_slice(&panel);
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn encode_body(&self) -> Vec<u8> {
        self.body.clone()
    }
}
