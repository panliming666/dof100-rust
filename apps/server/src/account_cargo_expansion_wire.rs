//! 仅从已提交的首次账号金库扩容凭据规划原版 C306 与主 N13。
use crate::{
    CommittedAccountCargoExpansion, InventorySyncError, TrustedInventoryProjection,
    inventory_sync::plan_main_bag,
};
use dof100_wire::{AccountCargo306Reply, InventoryNotification};

impl CommittedAccountCargoExpansion {
    /// 实际首次扩容双CAS及可信Cera证据已由应用层确认。此 body 不是完整同步序列。
    pub fn plan_expand306_reply(&self) -> AccountCargo306Reply {
        AccountCargo306Reply::Accepted
    }

    /// 仅提交后的角色主背包，不生成未知账号金库实际金币和物品的容器12。
    /// 同提交版本的完整可信钱包/143B属性与实际槽实例必须一致；不默认值或发送。
    pub fn plan_expand306_main_bag(
        &self,
        projection: Option<&TrustedInventoryProjection>,
    ) -> Result<InventoryNotification, InventorySyncError> {
        use InventorySyncError as E;
        let p = projection.ok_or(E::IncompleteProjection)?;
        let character = &self.receipt().character;
        if character.state.gold() > i32::MAX as u64 {
            return Err(E::QuantityOverflow);
        }
        let main = plan_main_bag(character, p)?;
        if p.worn_title.is_some() {
            return Err(E::IdentityMismatch);
        }
        Ok(main)
    }
}
