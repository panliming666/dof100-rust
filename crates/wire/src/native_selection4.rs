//! Original ordinary C4 request prefix and a *prepared* no-perk reply body.
//! This is not a selection, authorization, committed role, sending, or full
//! game entry. The caller must independently verify the current shared
//! authority and entire initialization sequence before any successful reply.
use crate::{MessageKey, WireError};

pub const NATIVE_SELECTION4_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 4,
};
pub const NATIVE_SELECTION4_NO_PERK_BYTES: usize = 221;

/// C# ordinary C4 reads only the first u16 little-endian ordered roster
/// index. Its length guard is >=2, not ==2; remaining bytes are uninterpreted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSelection4Request<'a> {
    roster_index: u16,
    uninterpreted_tail: &'a [u8],
}
impl<'a> NativeSelection4Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        let prefix = body.get(..2).ok_or(WireError::InvalidBodyLength)?;
        Ok(Self {
            roster_index: u16::from_le_bytes([prefix[0], prefix[1]]),
            uninterpreted_tail: &body[2..],
        })
    }
    pub fn roster_index(self) -> u16 {
        self.roster_index
    }
    pub fn uninterpreted_tail(self) -> &'a [u8] {
        self.uninterpreted_tail
    }
}

/// Exact original C4 failure bodies; the application, not this codec,
/// determines whether a trusted current selection was denied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSelection4Refusal {
    Unconfirmed1,
    Rejected20,
}
impl NativeSelection4Refusal {
    pub fn encode_body(self) -> [u8; 3] {
        match self {
            Self::Unconfirmed1 => [0, 1, 0],
            Self::Rejected20 => [0, 20, 0],
        }
    }
}

/// Explicit current-state projection supplied only by a trusted host.
/// No Default implementation or inference from creation, an old N2 frame,
/// request index, global clock, absent settings, or a stored birth profile.
/// Facts are not authorization, a shared-state receipt or proof of a session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinarySelection4Facts {
    pub ordinary_channel: bool,
    pub channel_type: u8,
    pub town: u32,
    pub area: u32,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
    pub pc_room: u8,
    pub black_diamond: bool,
    pub pending_story_restoration: bool,
    pub role_id: u64,
    pub created_utc_seconds: i64,
    pub fatigue_remaining: u32,
    pub fatigue_limit: u32,
    pub tutorial_finished: bool,
}

/// Pure 221-byte ordinary/no-perk body. Its fields mirror actual C#
/// but its existence does not assert successful selection or delivery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinarySelection4Body {
    body: [u8; NATIVE_SELECTION4_NO_PERK_BYTES],
}
impl PreparedOrdinarySelection4Body {
    pub fn new(facts: OrdinarySelection4Facts) -> Result<Self, WireError> {
        // Source confirmed fallback ordinary channel type22, login room
        // (38,1,450,234,5), with explicitly observed disabled perks only.
        if !facts.ordinary_channel
            || (
                facts.channel_type,
                facts.town,
                facts.area,
                facts.x,
                facts.y,
                facts.direction,
            ) != (22, 38, 1, 450, 234, 5)
            || facts.pc_room != 0
            || facts.black_diamond
            || facts.pending_story_restoration
            || facts.role_id == 0
            || facts.created_utc_seconds <= 0
            || facts.fatigue_remaining > facts.fatigue_limit
        {
            return Err(WireError::InvalidBodyValue);
        }
        let role = u16::try_from(facts.role_id).map_err(|_| WireError::InvalidBodyValue)?;
        let created =
            u32::try_from(facts.created_utc_seconds).map_err(|_| WireError::InvalidBodyValue)?;
        let limit = u16::try_from(facts.fatigue_limit).map_err(|_| WireError::InvalidBodyValue)?;
        let spent = u16::try_from(facts.fatigue_limit - facts.fatigue_remaining)
            .map_err(|_| WireError::InvalidBodyValue)?;
        let mut body = [0; NATIVE_SELECTION4_NO_PERK_BYTES];
        // S100 SelectAck246 -> BuildNativeEntryState -> ordinary town patch ->
        // SelectPerks removes its original one hardcoded 9-byte room row.
        body[0] = 1;
        body[5..9].copy_from_slice(&created.to_le_bytes());
        body[9..11].copy_from_slice(&role.to_le_bytes());
        body[11..13].copy_from_slice(&spent.to_le_bytes());
        body[13..15].copy_from_slice(&limit.to_le_bytes());
        // Premium count at 17 is zero, U32 at 18 is zero; the known
        // thirty U16/U32 rows have FFFF sentinel and zero value.
        for row in body[22..202].chunks_exact_mut(6) {
            row[..2].copy_from_slice(&u16::MAX.to_le_bytes());
        }
        // No extra rows and no pending story restoration in this supported
        // shape. Normal initial town anchored before the premium row removal.
        body[206..210].copy_from_slice(&facts.town.to_le_bytes());
        body[216] = u8::from(facts.tutorial_finished);
        Ok(Self { body })
    }
    pub fn body(&self) -> &[u8; NATIVE_SELECTION4_NO_PERK_BYTES] {
        &self.body
    }
    pub fn encode_body(&self) -> [u8; NATIVE_SELECTION4_NO_PERK_BYTES] {
        self.body
    }
}
