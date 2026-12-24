//! 从真实 C305 已提交回执派生限定的离线成功 body。
use crate::CommittedAccountCargo;
use dof100_wire::AccountCargo305Reply;

impl CommittedAccountCargo {
    /// 仅在双版本仓储成功且应用层确认提交回执后可调用。
    /// 当前没有完整钱包、主背包属性和账号金库内容，不能生成原版后续 N13。
    /// 只返回首个 body 的内容规划，不是完整 C305 回复序列，更不发送。
    pub fn plan_open305_reply(&self) -> AccountCargo305Reply {
        AccountCargo305Reply::Accepted
    }
}
