//! Ordinary account AdventureProgress N1337 data projection only.
//! No XP award, role-derived account calculation, or packet publication.
use crate::{MessageKey, WireError};

pub const NATIVE_ADVENTURE_PROGRESS1337_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1337,
};

/// Descriptive observation scope; not an account store or commit proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdventureProgress1337Scope {
    pub realm_id: u64,
    pub owner_id: u64,
    pub role_id: u16,
    pub account_revision: u64,
    pub role_revision: u64,
    pub selection_generation: u64,
}

/// Complete source current actor and account TeamProgress values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureProgress1337 {
    pub scope: AdventureProgress1337Scope,
    pub level: i32,
    pub experience: u64,
    pub next: u64,
    pub capsule: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreparedAdventureProgress1337 {
    body: [u8; 50],
}
impl PreparedAdventureProgress1337 {
    /// Source Packets.AdventureUpdate with a 40B block and zero tail.
    /// Upstream supplies the complete independently observed current account
    /// progression; a role XP delta is not sufficient evidence.
    pub fn new(
        expected: AdventureProgress1337Scope,
        current: Option<ObservedAdventureProgress1337>,
    ) -> Result<Self, WireError> {
        let current = current.ok_or(WireError::InvalidBodyValue)?;
        if expected != current.scope
            || expected.realm_id == 0
            || expected.owner_id == 0
            || expected.role_id == 0
            || expected.selection_generation == 0
            || current.level < 1
        {
            return Err(WireError::InvalidBodyValue);
        }
        let mut body = [0; 50];
        body[..2].copy_from_slice(&expected.role_id.to_le_bytes());
        body[2..6].copy_from_slice(&40u32.to_le_bytes());
        body[6..10].copy_from_slice(&current.level.to_le_bytes());
        body[14..22].copy_from_slice(&current.experience.to_le_bytes());
        body[22..30].copy_from_slice(&current.next.to_le_bytes());
        body[30..38].copy_from_slice(&current.capsule.to_le_bytes());
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; 50] {
        &self.body
    }
}
