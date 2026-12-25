//! Read-only ordinary N27 exclusion shape from the original selector.
//! No Grief page, selector directory, gate or actual entry authority.
use crate::{CheckedFrame, Direction, MessageKey, NativeSelector15ReplyShape, WireError};

pub const NATIVE_SELECTOR27_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 27,
};

/// An observed selected-role level, not an authentication or gate proof.
/// Original GriefSelectorAsync returns 47 zeros when the selected role is
/// below level 90; unknown state and all other exclusion causes are out of scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSelector27ExcludedShape<'a> {
    raw: &'a [u8],
}

impl<'a> NativeSelector27ExcludedShape<'a> {
    pub fn decode(
        _observed_ack: NativeSelector15ReplyShape<'_>,
        observed_role_level: Option<u8>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_SELECTOR27_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        if !observed_role_level.is_some_and(|level| (1..90).contains(&level)) {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 47 {
            return Err(WireError::InvalidBodyLength);
        }
        if body.iter().any(|&byte| byte != 0) {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        observed_ack: NativeSelector15ReplyShape<'_>,
        observed_role_level: Option<u8>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(observed_ack, observed_role_level, view.key(), view.body())
    }
}
