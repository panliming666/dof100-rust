//! 原生槽初始化和锁操作仅供可信内部业务，与角色版本共同持久化。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{NativeBagError, NativeBagState, NativeMoveOutcome, NativeMoveRequest};
use std::{error::Error, fmt};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeBagTransactionError {
    Domain(NativeBagError),
    Store(StoreError),
}
impl fmt::Display for NativeBagTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}
impl Error for NativeBagTransactionError {}
impl From<NativeBagError> for NativeBagTransactionError {
    fn from(e: NativeBagError) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for NativeBagTransactionError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMoveReceipt {
    pub character: VersionedCharacter,
    pub outcome: NativeMoveOutcome,
}
pub trait CharacterNativeBagRepository: CharacterRepository {
    fn move_native_bag(
        &self,
        expected: CharacterVersion,
        request: NativeMoveRequest,
    ) -> Result<NativeMoveReceipt, NativeBagTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let outcome = row.state.move_native_bag(request)?;
        let character = self.save(expected.revision, row.state)?;
        Ok(NativeMoveReceipt { character, outcome })
    }
    fn initialize_native_bag(
        &self,
        expected: CharacterVersion,
        state: NativeBagState,
    ) -> Result<VersionedCharacter, NativeBagTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        row.state.initialize_native_bag(state)?;
        Ok(self.save(expected.revision, row.state)?)
    }
    fn set_native_slot_lock(
        &self,
        expected: CharacterVersion,
        slot: u16,
        locked: bool,
    ) -> Result<VersionedCharacter, NativeBagTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        if !row.state.set_native_slot_lock(slot, locked)? {
            return Ok(row);
        }
        Ok(self.save(expected.revision, row.state)?)
    }
}
impl CharacterNativeBagRepository for MemoryCharacterRepository {}
#[cfg(unix)]
impl CharacterNativeBagRepository for crate::SnapshotFileRepository<'_> {}
