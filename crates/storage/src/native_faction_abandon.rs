//! Dedicated native C32 abandonment CAS for only questions 3868/3869.
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::native_faction_state::NativeFactionAbandonError;
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactionAbandonTransactionError {
    Domain(NativeFactionAbandonError),
    Store(StoreError),
}

impl fmt::Display for FactionAbandonTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => write!(f, "native faction abandon: {error:?}"),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for FactionAbandonTransactionError {}
impl From<NativeFactionAbandonError> for FactionAbandonTransactionError {
    fn from(error: NativeFactionAbandonError) -> Self {
        Self::Domain(error)
    }
}
impl From<StoreError> for FactionAbandonTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFactionAbandonWrite {
    row: VersionedCharacter,
    quest: u16,
}

impl NativeFactionAbandonWrite {
    pub fn row(&self) -> &VersionedCharacter {
        &self.row
    }
    pub fn quest(&self) -> u16 {
        self.quest
    }
}

impl VersionedCharacter {
    /// No arbitrary replacement argument. Only successful removal of an
    /// active unfinished native question yields a candidate revision+1.
    pub fn checked_faction_abandon(
        &self,
        expected: CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<NativeFactionAbandonWrite, FactionAbandonTransactionError> {
        if !current_player || self.state.owner() != expected.owner || self.state.id() != expected.id
        {
            return Err(StoreError::NotFound.into());
        }
        if self.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let mut state = self.state.clone();
        state.apply_native_faction_abandon(quest)?;
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(StoreError::RevisionOverflow)?;
        Ok(NativeFactionAbandonWrite {
            row: VersionedCharacter { state, revision },
            quest,
        })
    }
}

/// Must lock the actual owned selected row, revalidate original active
/// state and commit exactly the single candidate. No generic-save default.
pub trait CharacterFactionAbandonRepository: CharacterRepository {
    fn abandon_native_faction(
        &self,
        expected: CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<NativeFactionAbandonWrite, FactionAbandonTransactionError>;
}

impl CharacterFactionAbandonRepository for MemoryCharacterRepository {
    fn abandon_native_faction(
        &self,
        expected: CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<NativeFactionAbandonWrite, FactionAbandonTransactionError> {
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let current = rows
            .get_mut(&expected.id)
            .filter(|row| row.state.owner() == expected.owner)
            .ok_or(StoreError::NotFound)?;
        let candidate = current.checked_faction_abandon(expected, current_player, quest)?;
        *current = candidate.row().clone();
        Ok(candidate)
    }
}
