//! Native ordinary active-story C37 loading-complete request and prepared
//! C37/N30 pair. No room mutation, session authority or packet publication.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_STORY_LOAD37_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 37,
};
pub const NATIVE_STORY_READY30_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 30,
};

/// The original main C37 handler reads no request-body fields. Keep all
/// bounded opaque bytes; only the observed empty form prepares this pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryLoad37Request<'a> {
    opaque: &'a [u8],
}
impl<'a> NativeStoryLoad37Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        Ok(Self { opaque: body })
    }

    pub fn uninterpreted_body(self) -> &'a [u8] {
        self.opaque
    }

    pub fn encode(self) -> Vec<u8> {
        self.opaque.to_vec()
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 37 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryLoadRoom37 {
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

/// Descriptive observed scope, not an authorization token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryLoadScope37 {
    pub owner_id: u64,
    pub role_id: u64,
    pub active_quest: u16,
    pub dungeon: u32,
    pub map: u32,
}

/// Only already confirmed ordinary active-story loading with actual
/// PendingRoom becoming LoadedRooms in the same current run is supported.
/// Public observation fields cannot themselves establish these facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeStoryLoad37 {
    pub before: NativeStoryLoadScope37,
    pub after: NativeStoryLoadScope37,
    pub pending_room_before: Option<NativeStoryLoadRoom37>,
    pub loaded_room_after: Option<NativeStoryLoadRoom37>,
    pub pending_room_cleared: bool,
    pub before_dungeon_select_phase: bool,
    pub after_dungeon_phase: bool,
    pub same_active_ordinary_story_run: bool,
    pub actual_load_confirmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativeStoryLoad37Parts {
    reply: [u8; 1],
    ready: [u8; 5],
}
impl PreparedNativeStoryLoad37Parts {
    /// Source order: class1/C37 [1], then class0/N30 five zeros for
    /// ordinary loading. This is neither a full publication nor a
    /// state transition. Special runs and repeated Dungeon requests
    /// are outside this deliberately narrower observed subset.
    pub fn new(
        request: NativeStoryLoad37Request<'_>,
        observed: Option<ObservedNativeStoryLoad37>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let scope = observed.before;
        let room = observed
            .pending_room_before
            .ok_or(WireError::InvalidBodyValue)?;
        if !request.uninterpreted_body().is_empty()
            || scope != observed.after
            || scope.owner_id == 0
            || !(1..=u64::from(u16::MAX)).contains(&scope.role_id)
            || scope.active_quest == 0
            || scope.dungeon == 0
            || scope.map == 0
            || room.map != scope.map
            || observed.loaded_room_after != Some(room)
            || !observed.pending_room_cleared
            || !observed.before_dungeon_select_phase
            || !observed.after_dungeon_phase
            || !observed.same_active_ordinary_story_run
            || !observed.actual_load_confirmed
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            reply: [1],
            ready: [0; 5],
        })
    }

    pub fn reply_body(&self) -> &[u8; 1] {
        &self.reply
    }

    pub fn ready_body(&self) -> &[u8; 5] {
        &self.ready
    }

    /// Prepared source-ordered pair, not sent frames.
    pub fn ordered_parts(&self) -> [(MessageKey, &[u8]); 2] {
        [
            (NATIVE_STORY_LOAD37_REPLY_KEY, &self.reply),
            (NATIVE_STORY_READY30_KEY, &self.ready),
        ]
    }
}
