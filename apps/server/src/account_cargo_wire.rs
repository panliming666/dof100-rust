//! 从真实 C305 已提交回执派生限定的离线成功 body。
use crate::{
    CommittedAccountCargo, InventorySyncError, TrustedInventoryProjection,
    inventory_sync::plan_main_bag,
};
use dof100_wire::{AccountCargo305Reply, InventoryNotification};

impl CommittedAccountCargo {
    /// 仅在双版本仓储成功且应用层确认提交回执后可调用。
    /// 当前没有完整账号金库内容；主背包 N13 需要独立可信同版本投影。
    /// 只返回首个 body 的内容规划，不是完整 C305 回复序列，更不发送。
    pub fn plan_open305_reply(&self) -> AccountCargo305Reply {
        AccountCargo305Reply::Accepted
    }

    /// 只规划原版305之后的主背包 N13，不生成账号仓库容器12。
    /// 必须已有真实当前角色双CAS提交回执和完整可信同版本钱包/槽属性投影；
    /// 实际金库内容仍未知，禁止把容量头当空仓库或完整成功序列。
    pub fn plan_open305_main_bag(
        &self,
        projection: Option<&TrustedInventoryProjection>,
    ) -> Result<InventoryNotification, InventorySyncError> {
        use InventorySyncError as E;
        let projection = projection.ok_or(E::IncompleteProjection)?;
        let character = &self.receipt().character;
        if character.state.gold() > i32::MAX as u64 {
            return Err(E::QuantityOverflow);
        }
        let main = plan_main_bag(character, projection)?;
        if projection.worn_title.is_some() {
            return Err(E::IdentityMismatch);
        }
        Ok(main)
    }
}
