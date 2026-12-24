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

impl CharacterGoldTransferRepository for MemoryCharacterRepository {
    fn transfer_gold(&self, request: GoldTransfer) -> Result<TransferReceipt, TransferError> {
        if request.source.id == request.target.id {
            return Err(TransferError::SameCharacter);
        }
        if request.amount == 0 {
            return Err(TransferError::ZeroAmount);
        }

        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let checked_row = |key: CharacterVersion| {
            let current = rows
                .get(&key.id)
                .filter(|row| row.state.owner() == key.owner)
                .ok_or(StoreError::NotFound)?;
            if current.revision != key.revision {
                return Err(StoreError::RevisionConflict);
            }
            let mut next = current.clone();
            next.revision = current
                .revision
                .checked_add(1)
                .ok_or(StoreError::RevisionOverflow)?;
            Ok(next)
        };
        let mut source = checked_row(request.source)?;
        let mut target = checked_row(request.target)?;

        // 全部检查和余额运算只作用于副本；任意失败都不会改变仓储。
        source.state.spend_gold(request.amount)?;
        target.state.credit_gold(request.amount)?;

        rows.insert(request.source.id, source.clone());
        rows.insert(request.target.id, target.clone());
        Ok(TransferReceipt { source, target })
    }
}
