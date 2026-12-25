//! Source-exact ordinary free C71 selection request layout only.
//! No live receipt, draw, grant, action dispatch or publication.
use crate::WireError;

pub const NATIVE_FREE_CARD71_REQUEST_OPCODE: u16 = 71;

/// A syntax-only observation of one free-card selection. The original
/// accepts either a short tile byte or explicit free mode followed by tile.
/// A valid paid-mode request is recognized but outside this closed slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeFreeCard71Request<'a> {
    raw: &'a [u8],
    card_index: u8,
}

impl<'a> NativeFreeCard71Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        let card_index = match body {
            [tile] if *tile < 4 => *tile,
            [0, tile] if *tile < 4 => *tile,
            [1, tile] if *tile < 4 => return Err(WireError::UnsupportedMessage),
            [_] | [_, _] => return Err(WireError::InvalidBodyValue),
            _ => return Err(WireError::InvalidBodyLength),
        };
        Ok(Self {
            raw: body,
            card_index,
        })
    }

    pub fn card_index(self) -> u8 {
        self.card_index
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }
}
