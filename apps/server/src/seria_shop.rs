//! 只供可信原版普通商店数量事务测试，不开放普通 Command 或真实客户端。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, CharacterId, InventoryRules, NativeBagView, SeriaRoom, SeriaShopError,
    content_stage::ProgressionPolicy, native_stage_manifest::StageManifest,
};
use dof100_storage::{
    CharacterSeriaRepository, CharacterVersion, SeriaPurchaseReceipt, SeriaTransactionError,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SeriaShopContext {
    pub owner: AccountId,
    pub character: CharacterId,
    pub room: SeriaRoom,
}
impl From<SeriaTransactionError> for ErrorCode {
    fn from(error: SeriaTransactionError) -> Self {
        match error {
            SeriaTransactionError::Store(error) => error.into(),
            SeriaTransactionError::Domain(error) => match error {
                SeriaShopError::Inventory(error) => error.into(),
                SeriaShopError::Purchase(error) => error.into(),
                SeriaShopError::ContentStageDenied(_) => Self::EligibilityRequired,
                SeriaShopError::InsufficientMaterial => Self::InsufficientItems,
                SeriaShopError::NativeCapacity => Self::CapacityExceeded,
                SeriaShopError::LockedSlot => Self::ItemLocked,
                SeriaShopError::Native(dof100_domain::NativeBagError::MissingState) => {
                    Self::Unavailable
                }
                SeriaShopError::Native(dof100_domain::NativeBagError::InstanceOverflow) => {
                    Self::Overflow
                }
                _ => Self::InvalidCommand,
            },
        }
    }
}
pub struct SeriaShopService<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterSeriaRepository> SeriaShopService<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }
    /// Trusted policy and validated manifest are fixed at construction. The
    /// caller must establish the persisted realm authority independently.
    pub fn with_stage(
        store: &'a R,
        rules: &'a InventoryRules,
        policy: ProgressionPolicy,
        manifest: &'a StageManifest,
    ) -> StagedSeriaShopService<'a, R> {
        StagedSeriaShopService {
            service: Self::new(store, rules),
            policy,
            manifest,
        }
    }

    fn check_owner(
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
    ) -> Result<(), ErrorCode> {
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(())
    }

    fn check_view_owner(
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        view: &NativeBagView,
    ) -> Result<(), ErrorCode> {
        Self::check_owner(caller, expected, context)?;
        if caller != view.owner() || expected.id != view.character() {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(())
    }

    /// Original CN100 only. New native entry reads the actual persisted bag.
    pub fn buy_native_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, ErrorCode> {
        Self::check_owner(caller, expected, context)?;
        Ok(self
            .store
            .buy_seria_native(expected, self.rules, context.room, item, quantity)?)
    }
    /// caller/context/view 必须来自可信会话与同版本原生背包；当前没有实际接入方。
    pub fn buy_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, ErrorCode> {
        Self::check_view_owner(caller, expected, context, view)?;
        Ok(self.store.buy_seria_quantity(
            expected,
            self.rules,
            context.room,
            view,
            item,
            quantity,
        )?)
    }
}

/// Explicit stage-bound repository service; the request cannot select a stage.
/// This type has no legacy CN100 method or mutable policy/manifest.
pub struct StagedSeriaShopService<'a, R> {
    service: SeriaShopService<'a, R>,
    policy: ProgressionPolicy,
    manifest: &'a StageManifest,
}

impl<R: CharacterSeriaRepository> StagedSeriaShopService<'_, R> {
    pub fn buy_native_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, ErrorCode> {
        SeriaShopService::<R>::check_owner(caller, expected, context)?;
        Ok(self.service.store.buy_seria_native_with_stage(
            expected,
            self.service.rules,
            context.room,
            item,
            quantity,
            self.policy,
            self.manifest,
        )?)
    }

    pub fn buy_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, ErrorCode> {
        SeriaShopService::<R>::check_view_owner(caller, expected, context, view)?;
        Ok(self.service.store.buy_seria_quantity_with_stage(
            expected,
            self.service.rules,
            context.room,
            view,
            item,
            quantity,
            self.policy,
            self.manifest,
        )?)
    }
}
