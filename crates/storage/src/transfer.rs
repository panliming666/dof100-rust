//! 跨角色资产变更的合成事务契约。这里不定义原版交易规则，不承担用户认证。

use crate::{CharacterRepository, MemoryCharacterRepository, StoreError, VersionedCharacter};
use dof100_domain::{AccountId, CharacterId, DomainError};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterVersion {
    pub owner: AccountId,
    pub id: CharacterId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GoldTransfer {
    pub source: CharacterVersion,
    pub target: CharacterVersion,
    pub amount: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransferReceipt {
    pub source: VersionedCharacter,
    pub target: VersionedCharacter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferError {
    SameCharacter,
    ZeroAmount,
    Store(StoreError),
    Domain(DomainError),
}

impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameCharacter => f.write_str("source and target must differ"),
            Self::ZeroAmount => f.write_str("transfer amount must be positive"),
            Self::Store(error) => error.fmt(f),
            Self::Domain(error) => error.fmt(f),
        }
    }
}
impl Error for TransferError {}

impl From<StoreError> for TransferError {
    fn from(value: StoreError) -> Self {
        Self::Store(value)
    }
}
impl From<DomainError> for TransferError {
    fn from(value: DomainError) -> Self {
        Self::Domain(value)
    }
}

/// 必须由可信应用层校验双方角色归属及业务许可后调用。
/// 存储层保证两个余额与版本同时提交或均不改变，不等于实际游戏的交易协议。
pub trait CharacterGoldTransferRepository: CharacterRepository {
    fn transfer_gold(&self, request: GoldTransfer) -> Result<TransferReceipt, TransferError>;
}

impl GoldTransfer {
    /// 纯请求形状检查，先于仓储访问；与原有内存事务错误顺序一致。
    pub fn validate_request(self) -> Result<(), TransferError> {
        if self.source.id == self.target.id {
            return Err(TransferError::SameCharacter);
        }
        if self.amount == 0 {
            return Err(TransferError::ZeroAmount);
        }
        Ok(())
    }

    /// 计算已锁定真实记录的候选回执，不执行 I/O 或授权。
    /// 物理锁顺序可与逻辑方向不同，错误仍按源、目标、源扣、目标加检查。
    /// 调用方必须确保两份记录的保护持续到同一次原子提交。
    pub fn prepare_locked(
        self,
        source: Option<&VersionedCharacter>,
        target: Option<&VersionedCharacter>,
    ) -> Result<TransferReceipt, TransferError> {
        self.validate_request()?;
        let checked = |row: Option<&VersionedCharacter>, key: CharacterVersion| {
            let current = row
                .filter(|row| row.state.id() == key.id && row.state.owner() == key.owner)
                .ok_or(StoreError::NotFound)?;
            // 克隆状态保留原生槽、实例、穿戴及其他领域数据；
            // 复用单角色版本检查并在候选上提升版本。
            current.checked_replacement(key.revision, current.state.clone())
        };
        let mut source = checked(source, self.source)?;
        let mut target = checked(target, self.target)?;
        source.state.spend_gold(self.amount)?;
        target.state.credit_gold(self.amount)?;
        Ok(TransferReceipt { source, target })
    }
}

impl CharacterGoldTransferRepository for MemoryCharacterRepository {
    fn transfer_gold(&self, request: GoldTransfer) -> Result<TransferReceipt, TransferError> {
        request.validate_request()?;
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let receipt =
            request.prepare_locked(rows.get(&request.source.id), rows.get(&request.target.id))?;
        rows.insert(request.source.id, receipt.source.clone());
        rows.insert(request.target.id, receipt.target.clone());
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::Character;

    fn row(id: u64, owner: u64, revision: u64, gold: u64) -> VersionedCharacter {
        VersionedCharacter {
            state: Character::restore(
                CharacterId::new(id).unwrap(),
                AccountId::new(owner).unwrap(),
                "合成".into(),
                1,
                gold,
            )
            .unwrap(),
            revision,
        }
    }

    fn key(row: &VersionedCharacter) -> CharacterVersion {
        CharacterVersion {
            owner: row.state.owner(),
            id: row.state.id(),
            revision: row.revision,
        }
    }

    #[test]
    fn locked_preparation_keeps_source_first_error_priority_and_no_mutation() {
        let source = row(20, 1, 2, 5);
        let target = row(10, 2, 0, u64::MAX);
        let mut request = GoldTransfer {
            source: key(&source),
            target: key(&target),
            amount: 0,
        };
        request.source.revision = 1;
        assert_eq!(
            request.prepare_locked(None, None),
            Err(TransferError::ZeroAmount)
        );
        request.amount = 10;
        assert_eq!(
            request.prepare_locked(Some(&source), None),
            Err(StoreError::RevisionConflict.into())
        );
        request.source.revision = 2;
        assert_eq!(
            request.prepare_locked(Some(&source), None),
            Err(StoreError::NotFound.into())
        );
        request.target.revision = 1;
        assert_eq!(
            request.prepare_locked(Some(&source), Some(&target)),
            Err(StoreError::RevisionConflict.into())
        );
        request.target.revision = 0;
        assert_eq!(
            request.prepare_locked(Some(&source), Some(&target)),
            Err(TransferError::Domain(DomainError::InsufficientGold))
        );
        request.amount = 1;
        assert_eq!(
            request.prepare_locked(Some(&source), Some(&target)),
            Err(TransferError::Domain(DomainError::GoldOverflow))
        );
        assert_eq!((source.state.gold(), source.revision), (5, 2));
        assert_eq!((target.state.gold(), target.revision), (u64::MAX, 0));
    }
}
