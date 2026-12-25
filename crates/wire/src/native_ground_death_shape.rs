//! Read-only original GroundDeath N38 result layout.
//! A parsed row is not a death, current ground instance or reward receipt.
use crate::{
    CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, SERVER_HEADER_LENGTH, WireError,
};

pub const GROUND_DEATH38_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 38,
};
pub const GROUND_DEATH38_SCENE_ROW_BYTES: usize = 153;
const DROP_BYTES: usize = 4 + GROUND_DEATH38_SCENE_ROW_BYTES + 4;
const FIXED_BYTES: usize = 9;
const MAX_BODY: usize = MAX_FRAME_LENGTH - SERVER_HEADER_LENGTH;

/// Original scene row, not an inventory slot. Fields describe bytes
/// present in the source layout; no template, quantity or ownership
/// eligibility can be inferred from them. Preserve unknown attributes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroundDeath38Row<'a> {
    key: u32,
    raw_scene_row: &'a [u8; GROUND_DEATH38_SCENE_ROW_BYTES],
    reported_owner: u16,
}
impl<'a> GroundDeath38Row<'a> {
    pub fn object_key_candidate(self) -> u32 {
        self.key
    }

    pub fn scene_candidate(self) -> u16 {
        u16::from_le_bytes([self.raw_scene_row[0], self.raw_scene_row[1]])
    }

    pub fn reported_template(self) -> u32 {
        u32::from_le_bytes([
            self.raw_scene_row[2],
            self.raw_scene_row[3],
            self.raw_scene_row[4],
            self.raw_scene_row[5],
        ])
    }

    pub fn reported_quantity(self) -> u32 {
        u32::from_le_bytes([
            self.raw_scene_row[6],
            self.raw_scene_row[7],
            self.raw_scene_row[8],
            self.raw_scene_row[9],
        ])
    }

    pub fn reported_owner(self) -> u16 {
        self.reported_owner
    }

    pub fn raw_scene_row(self) -> &'a [u8; GROUND_DEATH38_SCENE_ROW_BYTES] {
        self.raw_scene_row
    }

    pub fn opaque_attributes(self) -> &'a [u8] {
        &self.raw_scene_row[10..]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroundDeath38Shape<'a> {
    raw: &'a [u8],
    actor: u16,
    rows: Vec<GroundDeath38Row<'a>>,
}
impl<'a> GroundDeath38Shape<'a> {
    /// Source GroundDeath builder only: actor/count u16, each key u32,
    /// 153-byte scene row, FFFF u16 and reported owner u16, fixed five
    /// trailing bytes. Other N38 variants may have the same length;
    /// matching a byte shape does not identify a gameplay branch.
    /// Zero-row and replay shapes are not evidence of a new death.
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() < FIXED_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        let actor = u16::from_le_bytes([body[0], body[1]]);
        let count = usize::from(u16::from_le_bytes([body[2], body[3]]));
        if body.len() != FIXED_BYTES + count * DROP_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        let rows_end = 4 + count * DROP_BYTES;
        if body[rows_end..] != [0, 0, 255, 0, 0] {
            return Err(WireError::InvalidBodyValue);
        }
        let mut rows = Vec::with_capacity(count);
        for bytes in body[4..rows_end].chunks_exact(DROP_BYTES) {
            let row_end = 4 + GROUND_DEATH38_SCENE_ROW_BYTES;
            if bytes[row_end..row_end + 2] != [255, 255] {
                return Err(WireError::InvalidBodyValue);
            }
            let raw_scene_row = bytes[4..row_end]
                .try_into()
                .map_err(|_| WireError::InvalidBodyLength)?;
            rows.push(GroundDeath38Row {
                key: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
                raw_scene_row,
                reported_owner: u16::from_le_bytes([bytes[row_end + 2], bytes[row_end + 3]]),
            });
        }
        Ok(Self {
            raw: body,
            actor,
            rows,
        })
    }

    pub fn reported_actor(&self) -> u16 {
        self.actor
    }

    /// Preserve source order and every reported row. No implicit dedup,
    /// map binding, item classification, or authorization of pickup.
    pub fn rows(&self) -> &[GroundDeath38Row<'a>] {
        &self.rows
    }

    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != GROUND_DEATH38_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}
