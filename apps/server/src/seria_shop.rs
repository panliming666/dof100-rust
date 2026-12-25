//! 只供可信原版普通商店数量事务测试，不开放普通 Command 或真实客户端。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, CharacterId, InventoryRules, NativeBagView, SeriaRoom, SeriaShopError,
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
    /// 新原生入口不接受客户端或调用方的锁/槽投影；只读取同版本持久状态。
    pub fn buy_native_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: SeriaShopContext,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, ErrorCode> {
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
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
        if caller != expected.owner
            || caller != context.owner
            || caller != view.owner()
            || expected.id != context.character
            || expected.id != view.character()
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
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
