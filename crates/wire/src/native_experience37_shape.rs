//! Original ordinary N37 experience data projection. No level or SP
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

fn projected_experience(observed: ObservedNativeExperience37) -> Result<u64, WireError> {
    if !(1..=100).contains(&observed.level) {
        return Err(WireError::InvalidBodyValue);
    }
    Ok(if observed.level == 100 {
        CLIENT_LEVEL_100_EXPERIENCE
    } else {
        observed.stored_experience
    })
}

/// Prepared data only, based on a complete observed current role projection.
/// The original wire cap does not change the observed stored experience.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreparedNativeExperience37 {
    observed: ObservedNativeExperience37,
    body: [u8; 91],
}

impl PreparedNativeExperience37 {
    pub fn new(observed: Option<ObservedNativeExperience37>) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let experience = projected_experience(observed)?;
        let mut body = [0; 91];
        body[0] = observed.level;
        body[1..9].copy_from_slice(&experience.to_le_bytes());
        body[13..15].copy_from_slice(&observed.available_sp.to_le_bytes());
        body[15..17].copy_from_slice(&observed.available_sp.to_le_bytes());
        Ok(Self { observed, body })
    }

    pub fn observed(self) -> ObservedNativeExperience37 {
        self.observed
    }

    pub fn body(&self) -> &[u8; 91] {
        &self.body
    }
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
        let expected_experience = projected_experience(observed)?;
        if body.len() != 91 {
            return Err(WireError::InvalidBodyLength);
        }
        let projected_experience = u64::from_le_bytes([
            body[1], body[2], body[3], body[4], body[5], body[6], body[7], body[8],
        ]);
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
