//! 赛丽亚数量/支付事务；原生槽投影仍非持久化状态。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{InventoryRules, NativeBagView, SeriaRoom, SeriaShopError, SeriaSlotPlan};
use std::{error::Error, fmt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeriaPurchaseReceipt {
    pub character: VersionedCharacter,
    pub slot_plan: SeriaSlotPlan,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeriaTransactionError {
    Domain(SeriaShopError),
    Store(StoreError),
}
impl fmt::Display for SeriaTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}
impl Error for SeriaTransactionError {}
impl From<SeriaShopError> for SeriaTransactionError {
    fn from(e: SeriaShopError) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for SeriaTransactionError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// 仅供可信应用层，房间/原生槽视图和锁必须已由实际运行时验证。
pub trait CharacterSeriaRepository: CharacterRepository {
    fn buy_seria_quantity(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        room: SeriaRoom,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, SeriaTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision || view.revision() != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let slot_plan = snapshot
            .state
            .buy_seria_quantity(rules, room, view, item, quantity)?;
        let character = self.save(expected.revision, snapshot.state)?;
        Ok(SeriaPurchaseReceipt {
            character,
            slot_plan,
        })
    }
}
impl CharacterSeriaRepository for MemoryCharacterRepository {}
#[cfg(unix)]
impl CharacterSeriaRepository for crate::SnapshotFileRepository<'_> {}
