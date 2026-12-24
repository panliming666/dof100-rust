//! 普通入口耗费、日锚及去重记录使用同一角色 CAS。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{DungeonId, FatigueDay, FatigueError, OrdinaryDungeonCatalog};
use std::{error::Error, fmt, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FatigueTransactionError {
    Domain(FatigueError),
    Store(StoreError),
}
impl fmt::Display for FatigueTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}
impl Error for FatigueTransactionError {}
impl From<FatigueError> for FatigueTransactionError {
    fn from(e: FatigueError) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for FatigueTransactionError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// 输入的日期、目录和入场事件必须来自可信服务层。
pub trait CharacterFatigueRepository: CharacterRepository {
    fn refresh_fatigue(
        &self,
        expected: CharacterVersion,
        day: FatigueDay,
    ) -> Result<VersionedCharacter, FatigueTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        if !snapshot.state.refresh_fatigue(day)? {
            return Ok(snapshot);
        }
        Ok(self.save(expected.revision, snapshot.state)?)
    }
    fn admit_ordinary(
        &self,
        expected: CharacterVersion,
        catalog: &OrdinaryDungeonCatalog,
        id: DungeonId,
        day: FatigueDay,
        entry: NonZeroU64,
    ) -> Result<VersionedCharacter, FatigueTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        snapshot.state.admit_ordinary(catalog, id, day, entry)?;
        Ok(self.save(expected.revision, snapshot.state)?)
    }
}
impl CharacterFatigueRepository for MemoryCharacterRepository {}
#[cfg(unix)]
impl CharacterFatigueRepository for crate::SnapshotFileRepository<'_> {}
