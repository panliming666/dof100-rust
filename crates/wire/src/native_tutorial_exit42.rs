//! Original C42 tutorial exit request observation and the narrow actual
//! job9 prepared return ACK shape. No game state change, completion grant,
//! settlement, authority, online/Town mutation or network publication.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_TUTORIAL_EXIT42_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 42,
};

/// The original main C42 handler reads no request-body fields. Preserve the
/// bounded bytes for offline inspection, rather than guessing their meaning.
/// Only the captured empty request can prepare this closed tutorial result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeTutorialExit42Request<'a> {
    opaque: &'a [u8],
}
impl<'a> NativeTutorialExit42Request<'a> {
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
        if view.key().opcode != 42 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Descriptive externally observed original return, not an authoritative
/// role or repository receipt. The host must establish actual same-scope
/// completed tutorial and successful return before even preparing bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryTutorialExit42 {
    pub before_role_id: u64,
    pub returned_role_id: u64,
    pub job: u8,
    pub dungeon: u32,
    pub before_dungeon_phase: bool,
    pub returned_town_phase: bool,
    pub tutorial_finished_before: bool,
    pub tutorial_finished_after: bool,
    pub actual_return_confirmed: bool,
    pub town: u32,
    pub area: u8,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryTutorialExit42Body {
    body: [u8; 1],
}
impl PreparedOrdinaryTutorialExit42Body {
    /// Exact actual job9 ordinary tutorial 10001 return oracle scope.
    /// The public facts are not themselves authorization or proof of a
    /// committed game-state transition. Unknown/uncaptured shapes reject.
    pub fn new(
        request: NativeTutorialExit42Request<'_>,
        observed: Option<ObservedOrdinaryTutorialExit42>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        if !request.uninterpreted_body().is_empty()
            || !(1..=u64::from(u16::MAX)).contains(&observed.before_role_id)
            || observed.before_role_id != observed.returned_role_id
            || !observed.before_dungeon_phase
            || !observed.returned_town_phase
            || !observed.tutorial_finished_before
            || !observed.tutorial_finished_after
            || !observed.actual_return_confirmed
            || (
                observed.job,
                observed.dungeon,
                observed.town,
                observed.area,
                observed.x,
                observed.y,
                observed.direction,
            ) != (9, 10001, 38, 0, 1677, 222, 5)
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
