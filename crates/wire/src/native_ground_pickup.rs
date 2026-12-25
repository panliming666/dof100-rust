//! Original ordinary C43 request prefix and already obtained N39 pickup
//! result shapes. Read-only; no pickup, removal, wallet or grant operation.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const GROUND_PICKUP43_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 43,
};
pub const GROUND_PICKUP39_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 39,
};

/// Main ordinary ground handler reads the first four bytes. Other handlers
/// can use different semantics. Opaque bytes are retained, not interpreted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroundPickup43Request<'a> {
    raw: &'a [u8],
    key: u32,
}
impl<'a> GroundPickup43Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() < 4 {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self {
            raw: body,
            key: u32::from_le_bytes([body[0], body[1], body[2], body[3]]),
        })
    }

    pub fn object_key_candidate(self) -> u32 {
        self.key
    }

    pub fn opaque_tail(self) -> &'a [u8] {
        &self.raw[4..]
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 43 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Only known ordinary source reply shapes. A success byte does not
/// establish an actual current drop, a durable receipt or a new credit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroundPickup43ReplyShape {
    Success,
    Rejected22,
}
impl GroundPickup43ReplyShape {
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key != GROUND_PICKUP43_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        match body {
            [1] => Ok(Self::Success),
            [0, 22, 0] => Ok(Self::Rejected22),
            _ if !matches!(body.len(), 1 | 3) => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
}

/// Descriptive packet fields, not a current drop or asset receipt.
/// Item N39 does not contain an item template or a new stack count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroundPickup39Fields {
    Item {
        object_key: u32,
        reported_picker: u16,
        reported_target_slot: u16,
    },
    Gold {
        object_key: u32,
        reported_picker: u16,
        reported_amount: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroundPickup39Shape<'a> {
    raw: &'a [u8],
    fields: GroundPickup39Fields,
}
impl<'a> GroundPickup39Shape<'a> {
    /// Decode already obtained ordinary item19B / solo-gold55B result
    /// against the observed four-byte request. The key echo and original
    /// constants are shape checks only. Unknown request tails and future
    /// special/party formats are outside this narrow interpretation.
    pub fn decode(
        request: GroundPickup43Request<'_>,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if !request.opaque_tail().is_empty() {
            return Err(WireError::InvalidBodyValue);
        }
        if !matches!(body.len(), 19 | 55) {
            return Err(WireError::InvalidBodyLength);
        }
        let object_key = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        if object_key != request.object_key_candidate() {
            return Err(WireError::InvalidBodyValue);
        }
        let reported_picker = u16::from_le_bytes([body[4], body[5]]);
        let fields = if body.len() == 19 {
            if body[6..14] != [0; 8] || body[14..16] != body[4..6] || body[18] != 0 {
                return Err(WireError::InvalidBodyValue);
            }
            GroundPickup39Fields::Item {
                object_key,
                reported_picker,
                reported_target_slot: u16::from_le_bytes([body[16], body[17]]),
            }
        } else {
            if body[6] != 1 || body[11] != 1 || body[12..].iter().any(|&byte| byte != 0) {
                return Err(WireError::InvalidBodyValue);
            }
            GroundPickup39Fields::Gold {
                object_key,
                reported_picker,
                reported_amount: u32::from_le_bytes([body[7], body[8], body[9], body[10]]),
            }
        };
        Ok(Self { raw: body, fields })
    }

    pub fn fields(self) -> GroundPickup39Fields {
        self.fields
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        request: GroundPickup43Request<'_>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key() != GROUND_PICKUP39_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(request, view.body())
    }
}
