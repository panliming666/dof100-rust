//! Original ordinary story C16 request syntax and narrow prepared ACK.
//! No fatigue debit, map selection, authorization or network publication.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_STORY_ENTRY16_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 16,
};

/// The original common C16 prefix is a LE u32 requested dungeon and a
/// difficulty byte 0..=4. The remaining bytes are not interpreted here;
/// specialized branches can have different rules and rewrite selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryEntry16Request<'a> {
    raw: &'a [u8],
    dungeon: u32,
}
impl<'a> NativeStoryEntry16Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() < 5 {
            return Err(WireError::InvalidBodyLength);
        }
        if body[4] > 4 {
            return Err(WireError::InvalidBodyValue);
        }
        let dungeon = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        Ok(Self { raw: body, dungeon })
    }

    pub fn requested_dungeon(self) -> u32 {
        self.dungeon
    }

    pub fn requested_difficulty(self) -> u8 {
        self.raw[4]
    }

    pub fn opaque_tail(self) -> &'a [u8] {
        &self.raw[5..]
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn encode(self) -> Vec<u8> {
        self.raw.to_vec()
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 16 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Descriptive observation of a real original accepted ordinary story
/// route entry, not an authentication token or committed repository result.
/// The host establishes the gate, actual accepted quest, route, exact
/// saved fatigue, current account/role and phase before preparing bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeStoryEntry16 {
    pub before_owner_id: u64,
    pub after_owner_id: u64,
    pub before_role_id: u64,
    pub after_role_id: u64,
    pub active_quest: u16,
    pub accepted_story_route_dungeon: u32,
    pub after_dungeon: u32,
    pub after_difficulty: u8,
    pub original_route_first_map: u32,
    pub after_map: u32,
    pub before_fatigue: u32,
    pub after_fatigue: u32,
    pub before_town_phase: bool,
    pub after_dungeon_select_phase: bool,
    pub actual_ordinary_story_entry_confirmed: bool,
    pub actual_paid_saved_state_confirmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativeStoryEntry16Body {
    body: [u8; 4],
}
impl PreparedNativeStoryEntry16Body {
    /// Only the observed 25-byte difficulty-zero ordinary paid story
    /// request, with the known zero tail and exactly one saved fatigue
    /// decrease. No derived route metadata or generic entry authority.
    pub fn new(
        request: NativeStoryEntry16Request<'_>,
        observed: Option<ObservedNativeStoryEntry16>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        if request.raw().len() != 25
            || request.requested_difficulty() != 0
            || request.opaque_tail() != [0; 20]
            || request.requested_dungeon() == 0
            || observed.before_owner_id == 0
            || observed.before_owner_id != observed.after_owner_id
            || !(1..=u64::from(u16::MAX)).contains(&observed.before_role_id)
            || observed.before_role_id != observed.after_role_id
            || observed.active_quest == 0
            || request.requested_dungeon() != observed.accepted_story_route_dungeon
            || request.requested_dungeon() != observed.after_dungeon
            || observed.after_difficulty != 0
            || observed.original_route_first_map == 0
            || observed.original_route_first_map != observed.after_map
            || observed.before_fatigue.checked_sub(1) != Some(observed.after_fatigue)
            || !observed.before_town_phase
            || !observed.after_dungeon_select_phase
            || !observed.actual_ordinary_story_entry_confirmed
            || !observed.actual_paid_saved_state_confirmed
        {
            return Err(WireError::InvalidBodyValue);
        }
        let id = u16::try_from(observed.after_role_id).map_err(|_| WireError::InvalidBodyValue)?;
        let [lo, hi] = id.to_le_bytes();
        Ok(Self {
            body: [1, 3, lo, hi],
        })
    }

    pub fn body(&self) -> &[u8; 4] {
        &self.body
    }

    pub fn encode_body(&self) -> [u8; 4] {
        self.body
    }
}
