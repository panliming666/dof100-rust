//! Native ActiveDungeonRoute C45 room request and narrow ordinary-cell
//! prepared ACK. Not the generic two-byte room prefix, no tutorial/other
//! special-route authorization, actual room change, N29 or reward.
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const NATIVE_STORY_ROOM45_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 45,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStoryRoom45Transition {
    Cell,
    Layer,
}

/// The original active story-route handler requires 64 or 100 bytes and
/// reads x/y at 0/1, transition at 10. Retain every byte. The fact that a
/// layer request has valid syntax proves neither its target nor its allowed
/// transition. Other handlers have different semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryRoom45Request<'a> {
    raw: &'a [u8],
    transition: NativeStoryRoom45Transition,
}
impl<'a> NativeStoryRoom45Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if !matches!(body.len(), 64 | 100) {
            return Err(WireError::InvalidBodyLength);
        }
        let transition = match body[10] {
            0 => NativeStoryRoom45Transition::Cell,
            1 => NativeStoryRoom45Transition::Layer,
            _ => return Err(WireError::InvalidBodyValue),
        };
        Ok(Self {
            raw: body,
            transition,
        })
    }

    pub fn x(self) -> u8 {
        self.raw[0]
    }

    pub fn y(self) -> u8 {
        self.raw[1]
    }

    pub fn transition(self) -> NativeStoryRoom45Transition {
        self.transition
    }

    /// All original bytes, not a reconstructed movement packet.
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
        if view.key().opcode != 45 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Explicit descriptive host observation of one already confirmed actual
/// ordinary-cell move on the active accepted native story route. No public
/// fields are an authentication or scene commit receipt. The host must
/// establish actual identity, route, loaded room, all gates and target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeStoryCellMove45 {
    pub before_role_id: u64,
    pub after_role_id: u64,
    pub active_quest: u16,
    pub before_dungeon: u32,
    pub after_dungeon: u32,
    pub before_map: u32,
    pub after_map: u32,
    pub target_x: u8,
    pub target_y: u8,
    pub active_ordinary_story_route: bool,
    pub before_dungeon_phase: bool,
    pub after_dungeon_select_phase: bool,
    pub actual_move_confirmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativeStoryCellMove45Body {
    body: [u8; 1],
}
impl PreparedNativeStoryCellMove45Body {
    /// Only the verified ordinary 64-byte cell-transition shape, with an
    /// explicitly observed matching successful move into a different room.
    /// The 100-byte/layer/same-map warp forms are parsed but not supported
    /// for this first prepared success. No inferred map, layer or readiness.
    pub fn new(
        request: NativeStoryRoom45Request<'_>,
        observed: Option<ObservedNativeStoryCellMove45>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        if request.raw().len() != 64
            || request.transition() != NativeStoryRoom45Transition::Cell
            || !(1..=u64::from(u16::MAX)).contains(&observed.before_role_id)
            || observed.before_role_id != observed.after_role_id
            || observed.active_quest == 0
            || observed.before_dungeon == 0
            || observed.before_dungeon != observed.after_dungeon
            || observed.before_map == 0
            || observed.after_map == 0
            || observed.before_map == observed.after_map
            || (request.x(), request.y()) != (observed.target_x, observed.target_y)
            || !observed.active_ordinary_story_route
            || !observed.before_dungeon_phase
            || !observed.after_dungeon_select_phase
            || !observed.actual_move_confirmed
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { body: [1] })
    }

    pub fn body(&self) -> &[u8; 1] {
        &self.body
    }

    pub fn encode_body(&self) -> [u8; 1] {
        self.body
    }
}
