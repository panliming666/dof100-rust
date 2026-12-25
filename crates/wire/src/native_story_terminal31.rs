//! Read-only N31 terminal-clear notification shape for the actual ordinary
//! story3145 oracle. Does not settle, grant, publish or authorize anything.
use crate::{
    CheckedFrame, Direction, MessageKey, NativeStoryDeath39Request, NativeStoryResultScope46,
    WireError,
};

pub const NATIVE_STORY_TERMINAL31_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 31,
};

/// Descriptive external observations of one current, loaded ordinary run.
/// These public facts do not prove role ownership, death or a durable receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeStoryTerminal31 {
    pub before: NativeStoryResultScope46,
    pub after: NativeStoryResultScope46,
    pub observed_terminal_actor: u16,
    pub same_current_loaded_ordinary_run: bool,
    pub before_dungeon_phase: bool,
    pub after_dungeon_phase: bool,
    pub started_before: bool,
    pub started_after: bool,
    pub published_before: bool,
    pub published_after: bool,
}

/// One observed source-shaped notification, not a completion or hand-in result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryTerminal31Shape<'a> {
    raw: &'a [u8],
}

impl<'a> NativeStoryTerminal31Shape<'a> {
    pub fn decode(
        request: NativeStoryDeath39Request<'_>,
        observed: Option<ObservedNativeStoryTerminal31>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_STORY_TERMINAL31_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let scope = observed.before;
        if scope != observed.after
            || scope.owner_id == 0
            || !(1..=u64::from(u16::MAX)).contains(&scope.role_id)
            || (scope.active_quest, scope.dungeon, scope.map) != (3145, 3, 76126)
            || observed.observed_terminal_actor != 429
            || observed.observed_terminal_actor != request.actor_candidate()
            || !request.has_observed_zero_tail()
            || !observed.same_current_loaded_ordinary_run
            || !observed.before_dungeon_phase
            || !observed.after_dungeon_phase
            || observed.started_before
            || !observed.started_after
            || observed.published_before
            || observed.published_after
        {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 1 {
            return Err(WireError::InvalidBodyLength);
        }
        if body != [0] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        request: NativeStoryDeath39Request<'_>,
        observed: Option<ObservedNativeStoryTerminal31>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(request, observed, view.key(), view.body())
    }
}
