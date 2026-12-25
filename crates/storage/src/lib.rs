//! 独立角色存储边界。Memory 实现只用于合成测试；不替代持久化数据库。

use dof100_domain::{AccountId, Character, CharacterId};
use std::{collections::BTreeMap, error::Error, fmt, sync::RwLock};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionedCharacter {
    pub state: Character,
    pub revision: u64,
}

impl VersionedCharacter {
    /// 纯版本替换合同；调用前持久化实现须锁定实际当前记录。
    /// 与内存仓储相同，不执行 I/O，且失败不改变任何角色状态。
    pub fn checked_replacement(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<Self, StoreError> {
        if self.state.id() != state.id() || self.state.owner() != state.owner() {
            return Err(StoreError::NotFound);
        }
        if self.revision != expected_revision {
            return Err(StoreError::RevisionConflict);
        }
        if let Some(previous) = self.state.native_bag() {
            if state
                .native_bag()
                .is_none_or(|next| next.next_instance() < previous.next_instance())
            {
                return Err(StoreError::NativeStateWouldBeLost);
            }
        }
        if self.state.native_wear().is_some() && state.native_wear().is_none() {
            return Err(StoreError::NativeStateWouldBeLost);
        }
        // Generic asset writes must not erase or change original faction evidence.
        // Only the dedicated faction answer transaction can advance it.
        if self.state.native_faction().is_some()
            && self.state.native_faction() != state.native_faction()
        {
            return Err(StoreError::NativeStateWouldBeLost);
        }
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(StoreError::RevisionOverflow)?;
        Ok(Self { state, revision })
    }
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
            Self::NativeStateWouldBeLost => "refusing to lose initialized native character state",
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
    account_cargo: RwLock<BTreeMap<AccountId, VersionedAccountCargo>>,
    battle_pass: RwLock<BTreeMap<AccountId, VersionedBattlePass>>,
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
        let next = current.checked_replacement(expected_revision, state)?;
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

mod account_cargo;
pub use account_cargo::{
    AccountCargoOpenRequest, AccountCargoReceipt, AccountCargoRepository,
    AccountCargoTransactionError, AccountCargoVersion, VersionedAccountCargo,
};

mod account_cargo_expansion;
pub use account_cargo_expansion::{
    AccountCargoExpansionReceipt, AccountCargoExpansionRequest,
    AccountCargoExpansionTransactionError, AccountCargoFirstExpansionRepository,
};

mod battle_pass;
pub use battle_pass::{
    AccountBattlePassRepository, BattlePassOperation, BattlePassReceipt, BattlePassRequest,
    BattlePassTransactionError, BattlePassVersion, VersionedBattlePass,
};

mod battle_pass_snapshot;
pub use battle_pass_snapshot::{BattlePassSnapshotCodec, MAX_BATTLE_PASS_SNAPSHOT_BYTES};

mod native_faction;
pub use native_faction::{CharacterFactionRepository, FactionTransactionError, NativeFactionWrite};

mod native_faction_abandon;
pub use native_faction_abandon::{
    CharacterFactionAbandonRepository, FactionAbandonTransactionError, NativeFactionAbandonWrite,
};

pub mod memory_native_birth;

pub mod native_birth_codec;

pub mod native_pinned_birth_codec;

pub mod native_pinned_live_codec;

/// Closed fixed-level pinned state codec; the original NPL1 remains unchanged.
pub mod native_pinned_progression_codec;

pub use native_pinned_progression_codec::native_pinned_skill_codec;

pub mod native_live_roster;

pub mod native_shared_document;

pub mod memory_native_stage_tutorial;

/// Closed job9 tutorial XP witness; does not restore or authorize a live role.
pub use native_pinned_live_codec::native_pinned_job9_tutorial_codec;

/// Closed read-only post-tutorial observation; not a current-role store.
pub mod native_pinned_job9_post_tutorial;

/// Closed original job9 3145 current accepted state (not a standalone store).
pub mod native_pinned_job9_quest_codec;

pub mod native_pinned_job9_story_entry_codec;

pub mod native_adventure_challenge_codec;
pub mod native_current_role_assets_codec;
pub mod native_job9_story_combat_transcript;
pub mod native_job9_story_run_xp_candidate;
pub mod native_pinned_job9_consumed_codec;
pub mod native_pinned_job9_first_combat_codec;
pub mod native_pinned_job9_starter_disassembly;
pub mod native_pinned_job9_story_combat_codec;
pub mod native_pinned_job9_town_move_codec;
pub mod native_pinned_job9_town_quest_codec;

pub mod native_adventure_account_codec;
pub mod native_pinned_job9_story_clear_codec;

pub mod native_adventure_account_progress;
pub mod native_pinned_first_combat_repair_view;

pub mod native_job9_story_entry_stage;
