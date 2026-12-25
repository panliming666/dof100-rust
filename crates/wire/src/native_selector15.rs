//! Original ordinary C15 dungeon selector request and reply layout.
//! No gate, selection, dynamic N27, entry, payment or publication authority.
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const NATIVE_SELECTOR15_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 15,
};

/// The ordinary C# selector does not read request fields. Other special
/// routes dispatch independently; opaque bytes are not an ordinary selector proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSelector15Request<'a> {
    opaque: &'a [u8],
}

impl<'a> NativeSelector15Request<'a> {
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
        if view.key().opcode != 15 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}

/// Only the source-confirmed ordinary ACK layout corresponding to the observed
/// empty request. Matching bytes do not establish that any gate was opened,
/// a selector list was delivered, or any actual dungeon selection occurred.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSelector15ReplyShape<'a> {
    raw: &'a [u8],
}

impl<'a> NativeSelector15ReplyShape<'a> {
    pub fn decode(
        request: NativeSelector15Request<'_>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_SELECTOR15_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if !request.uninterpreted_body().is_empty() {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 3 {
            return Err(WireError::InvalidBodyLength);
        }
        if body != [1, 1, 0] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        request: NativeSelector15Request<'_>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(request, view.key(), view.body())
    }
}
