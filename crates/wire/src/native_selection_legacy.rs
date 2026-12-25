//! Source-exact, prepared-only ordinary Legacy perk selection bodies.
//! A trusted host must independently observe the current role, fatigue day,
//! launcher perks, shared authority and account contracts. Nothing here
//! selects a character, grants perks, or publishes successful entry.
use crate::{MessageKey, OrdinarySelection4Facts, PreparedOrdinarySelection4Body, WireError};

pub const NATIVE_SELECTION4_LEGACY_BYTES: usize = 230;
pub const LEGACY_PREMIUM1755_BYTES: usize = 10;
pub const LEGACY_PREMIUM1755_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1755,
};

// C# AddSoloPerks / PremiumList: one S-grade room, remaining UINT32_MAX
// encoded as a U64, no diamond. This is not a timed contract.
const LEGACY_ROW: [u8; 9] = [128, 255, 255, 255, 255, 0, 0, 0, 0];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryLegacySelection4Body {
    body: [u8; NATIVE_SELECTION4_LEGACY_BYTES],
}
impl PreparedOrdinaryLegacySelection4Body {
    /// Only a positive, current Legacy observation (room 2, no diamond).
    /// Unknown, disabled, other grades, diamond and nonordinary scope fail.
    /// The existing no-perk projection is reused only as a local byte layout,
    /// never as evidence that the current role's perks are disabled.
    pub fn new(facts: Option<OrdinarySelection4Facts>) -> Result<Self, WireError> {
        let facts = facts.ok_or(WireError::InvalidBodyValue)?;
        if facts.pc_room != 2 || facts.black_diamond {
            return Err(WireError::InvalidBodyValue);
        }
        let layout = PreparedOrdinarySelection4Body::new(OrdinarySelection4Facts {
            pc_room: 0,
            ..facts
        })?;
        let layout = layout.body();
        let mut body = [0; NATIVE_SELECTION4_LEGACY_BYTES];
        body[..17].copy_from_slice(&layout[..17]);
        body[17] = 1;
        body[18..27].copy_from_slice(&LEGACY_ROW);
        body[27..].copy_from_slice(&layout[18..]);
        Ok(Self { body })
    }
    pub fn body(&self) -> &[u8; NATIVE_SELECTION4_LEGACY_BYTES] {
        &self.body
    }
    pub fn encode_body(&self) -> [u8; NATIVE_SELECTION4_LEGACY_BYTES] {
        self.body
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedLegacyPremium1755 {
    body: [u8; LEGACY_PREMIUM1755_BYTES],
}
impl PreparedLegacyPremium1755 {
    /// The host must have observed both current launcher perks and the
    /// complete active timed-contract rows for the current account/time.
    /// The only supported projection contains no timed rows and one Legacy
    /// row. Unknown is not empty; expired/filtered entries must already have
    /// been resolved by the actual account authority, not this codec.
    pub fn new(
        observed_perks: Option<(u8, bool)>,
        observed_active_timed_contracts: Option<&[(u8, u64)]>,
    ) -> Result<Self, WireError> {
        let active = observed_active_timed_contracts.ok_or(WireError::InvalidBodyValue)?;
        if observed_perks != Some((2, false)) || !active.is_empty() {
            return Err(WireError::InvalidBodyValue);
        }
        let mut body = [0; LEGACY_PREMIUM1755_BYTES];
        body[0] = 1;
        body[1..].copy_from_slice(&LEGACY_ROW);
        Ok(Self { body })
    }
    pub fn body(&self) -> &[u8; LEGACY_PREMIUM1755_BYTES] {
        &self.body
    }
    pub fn encode_body(&self) -> [u8; LEGACY_PREMIUM1755_BYTES] {
        self.body
    }
}
