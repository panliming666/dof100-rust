//! Original ordinary N37 experience projection, read-only. No level or SP
//! mutation, gameplay-cap policy, grant, authorization or publication.
use crate::{CheckedFrame, Direction, MessageKey, WireError};

pub const NATIVE_EXPERIENCE37_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 37,
};
const CLIENT_LEVEL_100_EXPERIENCE: u64 = 5_317_313_722;

/// Explicit observed current role values, not a trusted role or XP receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNativeExperience37 {
    pub level: u8,
    pub stored_experience: u64,
    pub available_sp: u16,
}

/// Exact ordinary class0 N37 body. Class1 C37 loading reply is independent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeExperience37Shape<'a> {
    raw: &'a [u8],
    projected_experience: u64,
    observed: ObservedNativeExperience37,
}

impl<'a> NativeExperience37Shape<'a> {
    pub fn decode(
        observed: Option<ObservedNativeExperience37>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_EXPERIENCE37_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        // This ordinary role projection covers native levels 1..=100.
        // The source clamps client XP at >=100, not the stored XP.
        if !(1..=100).contains(&observed.level) {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 91 {
            return Err(WireError::InvalidBodyLength);
        }
        let projected_experience = u64::from_le_bytes([
            body[1], body[2], body[3], body[4], body[5], body[6], body[7], body[8],
        ]);
        let expected_experience = if observed.level == 100 {
            CLIENT_LEVEL_100_EXPERIENCE
        } else {
            observed.stored_experience
        };
        let first_sp = u16::from_le_bytes([body[13], body[14]]);
        let second_sp = u16::from_le_bytes([body[15], body[16]]);
        if body[0] != observed.level
            || projected_experience != expected_experience
            || first_sp != observed.available_sp
            || second_sp != observed.available_sp
            || body[9..13].iter().any(|&byte| byte != 0)
            || body[17..].iter().any(|&byte| byte != 0)
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            raw: body,
            projected_experience,
            observed,
        })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn level(self) -> u8 {
        self.observed.level
    }

    pub fn projected_experience(self) -> u64 {
        self.projected_experience
    }

    pub fn available_sp(self) -> u16 {
        self.observed.available_sp
    }

    pub fn inspect(
        observed: Option<ObservedNativeExperience37>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(observed, view.key(), view.body())
    }
}
