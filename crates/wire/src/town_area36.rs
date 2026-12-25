//! Original C36 ordinary town-location request and explicit no-selection
//! refusal preparation. Neither this request nor its bytes establish actual
//! position, scene authorization, selected/online state, or a successful move.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const TOWN_AREA36: u16 = 36;
pub const TOWN_AREA36_NO_SELECTION_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: TOWN_AREA36,
};

/// Original handler's generic location prefix. The absent direction in a
/// nine-byte body means keep the session's direction, not a default value.
/// Some source-specific portal branches interpret remaining bytes; this
/// ordinary codec leaves them intact and makes no assertion of semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TownArea36Request<'a> {
    town: u32,
    area: u8,
    x: u16,
    y: u16,
    direction: Option<u8>,
    uninterpreted_tail: &'a [u8],
}
impl<'a> TownArea36Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() < 9 {
            return Err(WireError::InvalidBodyLength);
        }
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        let direction = body.get(9).copied();
        let tail = if direction.is_some() {
            &body[10..]
        } else {
            &body[9..]
        };
        Ok(Self {
            town: u32::from_le_bytes([body[0], body[1], body[2], body[3]]),
            area: body[4],
            x: u16::from_le_bytes([body[5], body[6]]),
            y: u16::from_le_bytes([body[7], body[8]]),
            direction,
            uninterpreted_tail: tail,
        })
    }

    pub fn town(self) -> u32 {
        self.town
    }

    pub fn area(self) -> u8 {
        self.area
    }

    pub fn x(self) -> u16 {
        self.x
    }

    pub fn y(self) -> u16 {
        self.y
    }

    pub fn direction(self) -> Option<u8> {
        self.direction
    }

    pub fn uninterpreted_tail(self) -> &'a [u8] {
        self.uninterpreted_tail
    }

    /// Offline body roundtrip only, not a client frame or accepted location.
    pub fn encode(self) -> Vec<u8> {
        let mut body = self.town.to_le_bytes().to_vec();
        body.push(self.area);
        body.extend(self.x.to_le_bytes());
        body.extend(self.y.to_le_bytes());
        body.extend(self.direction);
        body.extend(self.uninterpreted_tail);
        body
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != TOWN_AREA36 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Descriptive trusted-host selection observation, not login or admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TownArea36SelectionObservation {
    KnownAbsent,
    KnownPresent,
}

/// Only the source-confirmed no-selected-role class1/op36 negative body.
/// The ordinary accepted transition uses actual N23/N24 notifications or
/// the existing TownBurst path, NOT a generic positive C36 ACK.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedTownArea36NoSelectionRefusal {
    body: [u8; 8],
}
impl PreparedTownArea36NoSelectionRefusal {
    /// Original lack-of-selection branch precedes location parsing. If the
    /// raw request has fewer than five bytes it echoes five zero bytes, not
    /// a partially read location. This is not a valid short move request.
    /// An unknown host observation cannot produce a refusal.
    pub fn new(
        raw_request_body: &[u8],
        observed: Option<TownArea36SelectionObservation>,
    ) -> Result<Self, WireError> {
        if raw_request_body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if observed != Some(TownArea36SelectionObservation::KnownAbsent) {
            return Err(WireError::InvalidBodyValue);
        }
        let mut body = [0; 8];
        body[1] = 20;
        if let Some(prefix) = raw_request_body.get(..5) {
            body[3..].copy_from_slice(prefix);
        }
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; 8] {
        &self.body
    }

    pub fn encode_body(&self) -> [u8; 8] {
        self.body
    }
}
