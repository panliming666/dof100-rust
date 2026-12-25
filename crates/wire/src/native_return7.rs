//! Original local C7 return-to-character-list request and obtained reply
//! shape. No actual role release, account reservation, roster or network.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_RETURN7_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 7,
};

/// The original C7 handler does not read request bytes. Preserve bounded
/// opaque bytes, but interpret a reply only for the observed empty form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeReturn7Request<'a> {
    opaque: &'a [u8],
}
impl<'a> NativeReturn7Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        Ok(Self { opaque: body })
    }

    pub fn uninterpreted_body(self) -> &'a [u8] {
        self.opaque
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 7 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Obtained original local AckU32(0) body only. The bytes do not prove the
/// account reservation was released, the old role left or a new roster
/// was committed, current or delivered. Other server variants unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeReturn7ReplyShape<'a> {
    raw: &'a [u8],
}
impl<'a> NativeReturn7ReplyShape<'a> {
    pub fn decode(
        request: NativeReturn7Request<'_>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_RETURN7_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if !request.uninterpreted_body().is_empty() {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 5 {
            return Err(WireError::InvalidBodyLength);
        }
        if body != [1, 0, 0, 0, 0] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        request: NativeReturn7Request<'_>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        Self::decode(request, view.key(), view.body())
    }
}
