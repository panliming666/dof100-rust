//! 独立角色存储边界。Memory 实现只用于合成测试；不替代持久化数据库。

use dof100_domain::{AccountId, Character, CharacterId};
use std::{collections::BTreeMap, error::Error, fmt, sync::RwLock};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionedCharacter {
    pub state: Character,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    NotFound,
    AlreadyExists,
    RevisionConflict,
    RevisionOverflow,
    Unavailable,
    CommitOutcomeUnknown,
    NativeStateWouldBeLost,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "character not found",
            Self::AlreadyExists => "character already exists",
            Self::RevisionConflict => "character revision conflict",
            Self::RevisionOverflow => "character revision overflow",
            Self::Unavailable => "character store unavailable",
            Self::CommitOutcomeUnknown => "commit outcome unknown; reopen and reconcile",
            Self::NativeStateWouldBeLost => {
                "refusing to erase initialized native slot or worn state"
            }
        })
    }
}
impl Error for StoreError {}

/// 读取必须限定已由调用方验证的账号；提交采用版本比较，避免覆盖并发更新。
/// 本接口不实现身份验证，测试只传入合成账号。
pub trait CharacterRepository: Send + Sync {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError>;
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError>;
    fn save(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<VersionedCharacter, StoreError>;
}

#[derive(Default)]
pub struct MemoryCharacterRepository {
    rows: RwLock<BTreeMap<CharacterId, VersionedCharacter>>,
}

impl CharacterRepository for MemoryCharacterRepository {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        if rows.contains_key(&state.id()) {
            return Err(StoreError::AlreadyExists);
        }
        let id = state.id();
        let row = VersionedCharacter { state, revision: 0 };
        rows.insert(id, row.clone());
        Ok(row)
    }

    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        let rows = self.rows.read().map_err(|_| StoreError::Unavailable)?;
        rows.get(&id)
            .filter(|row| row.state.owner() == owner)
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    fn save(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<VersionedCharacter, StoreError> {
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let current = rows
            .get_mut(&state.id())
            .filter(|row| row.state.owner() == state.owner())
            .ok_or(StoreError::NotFound)?;
        if current.revision != expected_revision {
            return Err(StoreError::RevisionConflict);
        }
        if let Some(previous) = current.state.native_bag() {
            if state
                .native_bag()
                .is_none_or(|next| next.next_instance() < previous.next_instance())
            {
                return Err(StoreError::NativeStateWouldBeLost);
            }
        }
        if current.state.native_wear().is_some() && state.native_wear().is_none() {
            return Err(StoreError::NativeStateWouldBeLost);
        }
        let revision = current
            .revision
            .checked_add(1)
            .ok_or(StoreError::RevisionOverflow)?;
        let next = VersionedCharacter { state, revision };
        *current = next.clone();
        Ok(next)
    }
}

mod transfer;
pub use transfer::{
    CharacterGoldTransferRepository, CharacterVersion, GoldTransfer, TransferError, TransferReceipt,
};

mod inventory;
pub use inventory::{CharacterInventoryRepository, InventoryBatchError};

mod purchase;
pub use purchase::{CharacterPurchaseRepository, PurchaseReceipt, PurchaseTransactionError};

mod quest;
pub use quest::{CharacterQuestRepository, QuestTransactionError};

mod snapshot;
pub use snapshot::{MAX_SNAPSHOT_BYTES, SNAPSHOT_VERSION, SnapshotCodec, SnapshotError};

#[cfg(unix)]
mod file_repository;
#[cfg(unix)]
pub use file_repository::{FileRepositoryError, SnapshotFileRepository};

mod fatigue;
pub use fatigue::{CharacterFatigueRepository, FatigueTransactionError};

mod seria_shop;
pub use seria_shop::{CharacterSeriaRepository, SeriaPurchaseReceipt, SeriaTransactionError};

mod native_bag;
pub use native_bag::{CharacterNativeBagRepository, NativeBagTransactionError, NativeMoveReceipt};

mod native_wear;
pub use native_wear::{
    CharacterNativeWearRepository, NativeWearTransactionError, TitleExchangeReceipt,
};
