//! 任务日志、材料与奖励以角色版本一次提交。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{InventoryRules, QuestCatalog, QuestError, QuestId, VerifiedQuestEvent};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestTransactionError {
    Domain(QuestError),
    Store(StoreError),
}
impl fmt::Display for QuestTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for QuestTransactionError {}
impl From<QuestError> for QuestTransactionError {
    fn from(error: QuestError) -> Self {
        Self::Domain(error)
    }
}
impl From<StoreError> for QuestTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// 仅供可信应用层，必须事先核对身份、事件来源及业务许可。
pub trait CharacterQuestRepository: CharacterRepository {
    fn start_quest(
        &self,
        expected: CharacterVersion,
        catalog: &QuestCatalog,
        id: QuestId,
    ) -> Result<VersionedCharacter, QuestTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        snapshot.state.start_quest(catalog, id)?;
        Ok(self.save(expected.revision, snapshot.state)?)
    }

    fn advance_quest(
        &self,
        expected: CharacterVersion,
        catalog: &QuestCatalog,
        rules: &InventoryRules,
        id: QuestId,
        step: usize,
        event: VerifiedQuestEvent,
    ) -> Result<VersionedCharacter, QuestTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        snapshot
            .state
            .advance_quest(catalog, rules, id, step, event)?;
        Ok(self.save(expected.revision, snapshot.state)?)
    }
}
impl CharacterQuestRepository for MemoryCharacterRepository {}
