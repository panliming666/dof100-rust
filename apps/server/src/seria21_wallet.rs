//! 已提交 C21 的购买成功与绝对金币两种离线 body，不是完整或相邻发送序列。
use crate::{CommittedSeria21, Seria21ProjectionError, TrustedSeria21Projection};
use dof100_wire::{GoldWallet14, Seria21Reply};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seria21KnownReplyParts {
    purchase: Seria21Reply,
    gold: GoldWallet14,
}
impl Seria21KnownReplyParts {
    pub fn purchase(&self) -> &Seria21Reply {
        &self.purchase
    }
    pub fn gold(&self) -> GoldWallet14 {
        self.gold
    }
}

impl CommittedSeria21 {
    /// 只有已有真实提交凭据且原21成功投影通过后，才一起规划已证的两个body。
    /// N14余额取自该次已提交角色，不能由扣费或自报金额猜测。
    /// 原版在二者之间还可能发送装备/活动等通知，之后还有任务通知。
    pub fn plan_reply_and_gold_wallet(
        &self,
        projection: Option<&TrustedSeria21Projection>,
    ) -> Result<Seria21KnownReplyParts, Seria21ProjectionError> {
        use Seria21ProjectionError as E;
        let purchase = self.plan_reply(projection)?;
        let gold = u32::try_from(self.character().state.gold()).map_err(|_| E::ValueOverflow)?;
        let gold = GoldWallet14::new(gold).map_err(E::Wire)?;
        Ok(Seria21KnownReplyParts { purchase, gold })
    }
}
