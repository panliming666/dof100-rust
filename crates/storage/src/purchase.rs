//! 同一角色版本下同时提交金币扣除与购物篮物品发放。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{InventoryRules, ProductCatalog, PurchaseError, PurchaseLine};
use std::{error::Error, fmt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseReceipt {
    pub character: VersionedCharacter,
    pub gold_spent: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurchaseTransactionError {
    Domain(PurchaseError),
    Store(StoreError),
}
impl fmt::Display for PurchaseTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for PurchaseTransactionError {}
impl From<PurchaseError> for PurchaseTransactionError {
    fn from(error: PurchaseError) -> Self {
        Self::Domain(error)
    }
}
impl From<StoreError> for PurchaseTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// 账号、目录及背包规则必须来自可信应用层。整个角色状态由同一次 CAS 提交。
/// 同一旧版本重复请求会冲突；未实现跨版本持久化请求 ID 去重。
pub trait CharacterPurchaseRepository: CharacterRepository {
    fn purchase(
        &self,
        expected: CharacterVersion,
        catalog: &ProductCatalog,
        rules: &InventoryRules,
        lines: &[PurchaseLine],
    ) -> Result<PurchaseReceipt, PurchaseTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let gold_spent = snapshot.state.purchase(catalog, rules, lines)?;
        let character = self.save(expected.revision, snapshot.state)?;
        Ok(PurchaseReceipt {
            character,
            gold_spent,
        })
    }
}
impl CharacterPurchaseRepository for MemoryCharacterRepository {}
