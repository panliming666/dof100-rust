//! 物品数量批量事务的版本仓储边界。

use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{InventoryError, InventoryRules, ItemChange};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventoryBatchError {
    Domain(InventoryError),
    Store(StoreError),
}

impl fmt::Display for InventoryBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for InventoryBatchError {}
impl From<InventoryError> for InventoryBatchError {
    fn from(error: InventoryError) -> Self {
        Self::Domain(error)
    }
}
impl From<StoreError> for InventoryBatchError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// 调用方必须提供可信应用层已验证的账号作用域与物品规则。
/// 旧版本重放会被拒绝，但不是具有持久化请求 ID 的去重协议。
pub trait CharacterInventoryRepository: CharacterRepository {
    fn apply_inventory_batch(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        changes: &[ItemChange],
    ) -> Result<VersionedCharacter, InventoryBatchError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        snapshot.state.apply_inventory_batch(rules, changes)?;
        // CAS 比较真实仓储版本，防止读取后到提交前遭遇并发写入。
        Ok(self.save(expected.revision, snapshot.state)?)
    }
}

impl CharacterInventoryRepository for MemoryCharacterRepository {}
