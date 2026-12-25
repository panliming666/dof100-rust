//! 类型化合成应用服务入口。不实现登录、网络或原版客户端协议。
use dof100_domain::{
    AccountId, CharacterId, DomainError, InventoryError, InventoryRules, ItemChange,
    ProductCatalog, PurchaseError, PurchaseLine,
};
use dof100_storage::{
    CharacterGoldTransferRepository, CharacterInventoryRepository, CharacterPurchaseRepository,
    CharacterVersion, GoldTransfer, InventoryBatchError, PurchaseTransactionError, StoreError,
    TransferError, VersionedCharacter,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterRef {
    pub owner: AccountId,
    pub id: CharacterId,
}

/// 普通业务命令不允许指定任意金币或物品增发。身份由可信调用层单独传入。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Read(CharacterRef),
    Purchase {
        expected: CharacterVersion,
        lines: Vec<PurchaseLine>,
    },
    TransferGold(GoldTransfer),
}

/// 结构化合成响应，不含真实 DNF 消息号。转账只返回发起角色的已提交快照。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Response {
    Character(VersionedCharacter),
    Purchased {
        character: VersionedCharacter,
        gold_spent: u64,
    },
    Transferred {
        source: VersionedCharacter,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorCode {
    CharacterUnavailable,
    InvalidCommand,
    Conflict,
    InsufficientGold,
    InsufficientFatigue,
    InsufficientItems,
    ItemLocked,
    EligibilityRequired,
    CapacityExceeded,
    Overflow,
    Unavailable,
    CommitOutcomeUnknown,
}

impl From<StoreError> for ErrorCode {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NotFound => Self::CharacterUnavailable,
            StoreError::AlreadyExists | StoreError::RevisionConflict => Self::Conflict,
            StoreError::RevisionOverflow => Self::Overflow,
            StoreError::Unavailable => Self::Unavailable,
            StoreError::CommitOutcomeUnknown => Self::CommitOutcomeUnknown,
            StoreError::NativeStateWouldBeLost => Self::InvalidCommand,
        }
    }
}
impl From<DomainError> for ErrorCode {
    fn from(error: DomainError) -> Self {
        match error {
            DomainError::GoldOverflow => Self::Overflow,
            DomainError::InsufficientGold => Self::InsufficientGold,
            _ => Self::InvalidCommand,
        }
    }
}
impl From<InventoryError> for ErrorCode {
    fn from(error: InventoryError) -> Self {
        match error {
            InventoryError::QuantityOverflow(_) => Self::Overflow,
            InventoryError::InsufficientQuantity(_) => Self::InsufficientItems,
            InventoryError::NativeSlotStateRequired => Self::Unavailable,
            InventoryError::CapacityExceeded { .. } => Self::CapacityExceeded,
            _ => Self::InvalidCommand,
        }
    }
}
impl From<PurchaseError> for ErrorCode {
    fn from(error: PurchaseError) -> Self {
        match error {
            PurchaseError::InsufficientGold => Self::InsufficientGold,
            PurchaseError::PriceOverflow | PurchaseError::QuantityOverflow(_) => Self::Overflow,
            PurchaseError::Inventory(error) => error.into(),
            _ => Self::InvalidCommand,
        }
    }
}
impl From<PurchaseTransactionError> for ErrorCode {
    fn from(error: PurchaseTransactionError) -> Self {
        match error {
            PurchaseTransactionError::Domain(error) => error.into(),
            PurchaseTransactionError::Store(error) => error.into(),
        }
    }
}
impl From<InventoryBatchError> for ErrorCode {
    fn from(error: InventoryBatchError) -> Self {
        match error {
            InventoryBatchError::Domain(error) => error.into(),
            InventoryBatchError::Store(error) => error.into(),
        }
    }
}
impl From<TransferError> for ErrorCode {
    fn from(error: TransferError) -> Self {
        match error {
            TransferError::Store(error) => error.into(),
            TransferError::Domain(error) => error.into(),
            TransferError::SameCharacter | TransferError::ZeroAmount => Self::InvalidCommand,
        }
    }
}

/// 纯应用层组合现有领域及仓储事务；规则由服务端持有，不由请求传入。
/// 调用者必须已经在可信边界通过身份验证；此 API 不实施认证。
pub struct CharacterService<'a, R> {
    store: &'a R,
    catalog: &'a ProductCatalog,
    rules: &'a InventoryRules,
}

impl<'a, R> CharacterService<'a, R>
where
    R: CharacterPurchaseRepository + CharacterInventoryRepository + CharacterGoldTransferRepository,
{
    pub fn new(store: &'a R, catalog: &'a ProductCatalog, rules: &'a InventoryRules) -> Self {
        Self {
            store,
            catalog,
            rules,
        }
    }

    fn check_owner(caller: AccountId, owner: AccountId) -> Result<(), ErrorCode> {
        if caller != owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(())
    }

    pub fn execute(&self, caller: AccountId, command: Command) -> Result<Response, ErrorCode> {
        match command {
            Command::Read(reference) => {
                Self::check_owner(caller, reference.owner)?;
                Ok(Response::Character(self.store.load(caller, reference.id)?))
            }
            Command::Purchase { expected, lines } => {
                Self::check_owner(caller, expected.owner)?;
                let receipt = self
                    .store
                    .purchase(expected, self.catalog, self.rules, &lines)?;
                Ok(Response::Purchased {
                    character: receipt.character,
                    gold_spent: receipt.gold_spent,
                })
            }
            Command::TransferGold(request) => {
                // 跨账号许可尚无业务规范；当前只允许同账号角色间转账。
                Self::check_owner(caller, request.source.owner)?;
                Self::check_owner(caller, request.target.owner)?;
                let receipt = self.store.transfer_gold(request)?;
                Ok(Response::Transferred {
                    source: receipt.source,
                })
            }
        }
    }

    /// 只供可信服务端业务调用，不能直接由网络适配器映射用户输入。
    /// 发放或扣除许可必须由调用方独立校验；该接口只保证所有权及版本事务。
    pub fn apply_trusted_inventory(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        changes: &[ItemChange],
    ) -> Result<Response, ErrorCode> {
        Self::check_owner(caller, expected.owner)?;
        Ok(Response::Character(
            self.store
                .apply_inventory_batch(expected, self.rules, changes)?,
        ))
    }
}

mod quest;
pub use quest::{CharacterQuestEvent, QuestService};

mod fatigue;
pub use fatigue::{
    FatigueReceipt, FatigueRefreshReceipt, OrdinaryEntryEvent, OrdinaryEntryService,
};

mod seria_shop;
pub use seria_shop::{SeriaShopContext, SeriaShopService, StagedSeriaShopService};

mod native_move;
pub use native_move::{NativeMoveContext, NativeMoveService};

mod native_material_drag;
pub use native_material_drag::{
    NativeMaterialDragContext, NativeMaterialDragResult, NativeMaterialDragService,
    TrustedNativeMaterialDragEvidence,
};

mod native_sort;
pub use native_sort::{
    NativeSortContext, NativeSortResult, NativeSortService, TrustedNativeSortEvidence,
};

mod native_material_sort;
pub use native_material_sort::{
    NativeMaterialSortResult, NativeMaterialSortService, TrustedNativeMaterialMergeEvidence,
};

mod native_wear;
pub use native_wear::{NativeWearContext, NativeWearService};

mod c19;
pub use c19::{C19Execution, C19Intent, C19Result, C19Service, CommittedC19};

mod inventory_sync;
pub use inventory_sync::{
    InventorySyncError, InventorySyncPlan, ProjectedBagAttributes, ProjectedWornAttributes,
    TrustedInventoryProjection,
};

mod local_session;
pub use local_session::{
    LocalFeed, LocalMoveReply, LocalSessionError, LocalSessionHandle, LocalSessionHost,
    LocalTitleSyncPrelude,
};

mod account_cargo;
pub use account_cargo::{
    AccountCargoContext, AccountCargoHeaderProjection, AccountCargoHeaderRead, AccountCargoPhase,
    AccountCargoService, CommittedAccountCargo,
};

mod roger_production;
pub use roger_production::{
    CommittedRogerProduction, RogerProductionContext, RogerProductionPhase, RogerProductionRequest,
    RogerProductionService,
};

mod roger_production_wire;
pub use roger_production_wire::{Production25ProjectionError, TrustedProduction25Projection};

mod account_cargo_wire;

mod seria21;
pub use seria21::{
    CommittedSeria21, Seria21BagChange, Seria21Context, Seria21Phase, Seria21ProjectionError,
    Seria21Service, StagedSeria21Service, TrustedSeria21Projection,
};

mod native_collection;
pub use native_collection::{
    NativeCollectionQuestState, NativeCollectionReport, NativeCollectionService,
    SUPPORTED_NATIVE_COLLECTION_QUESTS,
};

mod native_charm;
pub use native_charm::{CommittedCharmMove, NativeCharmService};

mod seria21_wallet;
pub use seria21_wallet::Seria21KnownReplyParts;

mod seria21_bag_delta;
pub use seria21_bag_delta::{
    Seria21BagDeltaError, Seria21DeltaAttributes, Seria21KnownDeltaParts,
    TrustedSeria21BagDeltaProjection,
};

mod account_cargo_expansion;
pub use account_cargo_expansion::{
    AccountCargoExpansionService, CommittedAccountCargoExpansion, ExpansionCeraEvidence,
    TrustedExpansionCeraEvidence,
};

mod charm_c19;
pub use charm_c19::{CharmC19Context, CharmC19Service, CommittedCharmC19};

mod native_faction_question;
pub use native_faction_question::{
    CommittedFactionAnswer, FactionAnswerPlan, FactionAnswerService, FactionQuestionService,
    TrustedFactionAnswerContext, TrustedFactionQuestionState,
};

mod native_story_range;
pub use native_story_range::{StoryRangePlan, StoryRangeService, TrustedStoryRangeState};

mod account_cargo_expansion_wire;

mod battle_pass;
pub use battle_pass::{BattlePassService, CommittedBattlePass, TrustedBattlePassContext};

mod battle_pass_projection;
pub use battle_pass_projection::{BattlePassProjectionError, OrdinaryBattlePassProjection};

mod active_quest561;
pub use active_quest561::{
    ActiveQuest561Service, TrustedActiveQuest561, TrustedActiveQuest561Materials,
};

mod collection33;
pub use collection33::{
    Collection33Progress, Collection33Service, SUPPORTED_COLLECTION33_QUESTS,
    TrustedCollection33Context,
};

mod native_awakening_materials;
pub use native_awakening_materials::{
    AWAKENING_MATERIAL_GATES, AWAKENING_MATERIAL_REQUIREMENTS, AwakeningMaterialGate,
    AwakeningMaterialService, TrustedAwakeningMaterialState,
};

mod battle_pass1767;
pub use battle_pass1767::{
    BattlePass1767Error, BattlePass1767Service, CommittedBattlePass1767, TrustedShopVisit1767,
};

mod native_faction_abandon;
pub use native_faction_abandon::{
    CommittedFactionAbandon, FactionAbandonService, TrustedFactionAbandonContext,
};

mod native_title_sale;
pub use native_title_sale::{
    CommittedNativeTitleSale, NativeTitleSaleContext, NativeTitleSaleService,
    NativeTitleSaleServiceError,
};

mod native_creation5;
pub use native_creation5::{
    CommittedNativeCreation5, NativeCreation5Error, NativeCreation5Outcome, NativeCreation5Service,
    TrustedNativeCreation5Selection,
};

mod native_creation5_parts;
pub use native_creation5_parts::{
    NativeCreation5PreparationError, NativeCreation5ProjectionError, NativeCreation5ReceiptFacts,
    NativeCreation5ReplyParts, NativeCreation5RequestScope, NativeCreation5WalletFacts,
    parse_native_creation5_request, project_native_creation5_parts,
};

mod native_selection4;
pub use native_selection4::{
    IssuedNativeSelection4List, NativeSelection4Error, NativeSelection4Service,
};

pub mod native_hunt_projection;

mod content_stage_config;
pub use content_stage_config::{CONTENT_STAGE_ENV, HostContentStageConfig, HostContentStageError};

mod native_same_day_entry_parts;
pub use native_same_day_entry_parts::{
    NativeSameDayEntryPartsError, NativeSameDayEntryStateParts,
    project_same_day_native_entry_state_parts,
};

pub mod native_closed_starter_bag;
mod native_shared_material_view;
pub mod native_shared_seria_reply;
pub use native_shared_material_view::{PreparedSharedMaterialView, SharedMaterialProjectionError};

pub mod native_job9_story_room_session_plan;

pub mod native_early_quest561;

pub mod native_completed_quest342;

pub mod native_early_c31_parts;

pub mod native_early_completed_snapshot_parts;
