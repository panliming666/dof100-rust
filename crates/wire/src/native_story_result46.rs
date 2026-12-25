//! Original ordinary story C46 request observation and narrow single-role
//! prepared N34 play result. No standalone ACK46 or settlement operation.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_STORY_PLAY_RESULT34_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 34,
};

/// Main ordinary result handler reads rank at offset10, defaulting to
/// zero when absent. Keep all body bytes; specialized handlers and
/// other uses of the body are not interpreted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryResult46Request<'a> {
    raw: &'a [u8],
}
impl<'a> NativeStoryResult46Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        Ok(Self { raw: body })
    }

    pub fn reported_rank(self) -> Option<u8> {
        self.raw.get(10).copied()
    }

    pub fn ordinary_rank_with_source_fallback(self) -> u8 {
        self.reported_rank().unwrap_or(0)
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
        if view.key().opcode != 46 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Descriptive current cleared story scope, not authorization or a
/// committed settlement receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryResultScope46 {
    pub owner_id: u64,
    pub role_id: u64,
    pub active_quest: u16,
    pub dungeon: u32,
    pub map: u32,
}

/// Only actual newly saved ordinary solo result, for the same terminal
/// scene and account/role. Host must establish all these facts; no public
/// observation alone can cause a clear, consume or grant anything.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeStoryResult46 {
    pub before: NativeStoryResultScope46,
    pub after: NativeStoryResultScope46,
    pub observed_solo_result_member: u16,
    pub observed_rank: u8,
    pub observed_elapsed_ms: u32,
    pub same_active_ordinary_story_run: bool,
    pub before_dungeon_phase: bool,
    pub after_dungeon_phase: bool,
    pub terminal_clear_started: bool,
    pub published_before: bool,
    pub published_after: bool,
    pub actual_new_saved_result_confirmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativeStoryPlayResult34 {
    body: [u8; 16],
}
impl PreparedNativeStoryPlayResult34 {
    /// Narrow actual 16-byte zero request and single-member rankzero
    /// PlayResult projection. No standalone C46 ACK, N35 or rewards.
    pub fn new(
        request: NativeStoryResult46Request<'_>,
        observed: Option<ObservedNativeStoryResult46>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let scope = observed.before;
        if request.raw() != [0; 16]
            || scope != observed.after
            || scope.owner_id == 0
            || !(1..=u64::from(u16::MAX)).contains(&scope.role_id)
            || u64::from(observed.observed_solo_result_member) != scope.role_id
            || scope.active_quest == 0
            || scope.dungeon == 0
            || scope.map == 0
            || observed.observed_rank != request.ordinary_rank_with_source_fallback()
            || observed.observed_elapsed_ms > i32::MAX as u32
            || !observed.same_active_ordinary_story_run
            || !observed.before_dungeon_phase
            || !observed.after_dungeon_phase
            || !observed.terminal_clear_started
            || observed.published_before
            || !observed.published_after
            || !observed.actual_new_saved_result_confirmed
        {
            return Err(WireError::InvalidBodyValue);
        }
        let mut body = [0; 16];
        let elapsed = observed.observed_elapsed_ms.to_le_bytes();
        body[1..5].copy_from_slice(&elapsed);
        body[6] = observed.observed_rank;
        body[7] = 1;
        body[8] = 1;
        body[9..11].copy_from_slice(&observed.observed_solo_result_member.to_le_bytes());
        body[11..15].copy_from_slice(&elapsed);
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; 16] {
        &self.body
    }

    pub fn encode_body(&self) -> [u8; 16] {
        self.body
    }
}
