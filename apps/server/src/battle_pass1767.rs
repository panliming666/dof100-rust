//! 原版普通战令 C1767 的可信内部事务适配，不建立网络或实际会话。
use crate::{BattlePassService, CommittedBattlePass, TrustedBattlePassContext};
use dof100_domain::{AccountId, battle_pass::MissionCategory};
use dof100_storage::{
    AccountBattlePassRepository, BattlePassOperation, BattlePassTransactionError,
    BattlePassVersion, CharacterVersion, StoreError,
};
use dof100_wire::{BattlePass1767Intent, BattlePass1767Reply, BattlePass1767Request, WireError};

/// 可信商城到访事实，与实际选定的角色和账号战令两版本绑定；
/// 只能由独立可信宿主构造，客户端计数不是事实来源。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedShopVisit1767 {
    pub character: CharacterVersion,
    pub pass: BattlePassVersion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePass1767Error {
    Wire(WireError),
    VisitEvidenceRequired,
    VisitEvidenceMismatch,
    Transaction(BattlePassTransactionError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedBattlePass1767 {
    committed: CommittedBattlePass,
    reply: BattlePass1767Reply,
}

impl CommittedBattlePass1767 {
    pub fn committed(&self) -> &CommittedBattlePass {
        &self.committed
    }

    /// 仅已完成事务（含真实无变化重放）产生同次请求 payload 回显。
    pub fn reply(&self) -> BattlePass1767Reply {
        self.reply
    }
}

pub struct BattlePass1767Service<'a, R> {
    service: BattlePassService<'a, R>,
}

impl<'a, R: AccountBattlePassRepository> BattlePass1767Service<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self {
            service: BattlePassService::new(store),
        }
    }

    /// 只从实际通过双版本业务事务的结果生成原版回显；
    /// 错误/未知提交不自动重试或猜测失败 body。只操作任务XP，不发道具。
    pub fn apply_trusted(
        &self,
        caller: AccountId,
        context: TrustedBattlePassContext,
        visit: Option<TrustedShopVisit1767>,
        body: &[u8],
    ) -> Result<CommittedBattlePass1767, BattlePass1767Error> {
        use BattlePass1767Error as E;
        let selected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player && context.pass.owner == caller)
            .ok_or(E::Transaction(StoreError::NotFound.into()))?;
        let request = BattlePass1767Request::decode(body).map_err(E::Wire)?;
        let operation = match request.payload().intent() {
            BattlePass1767Intent::ShopVisit {
                mission_id,
                visit_count,
            } => {
                let proof = visit.ok_or(E::VisitEvidenceRequired)?;
                if proof.character != selected || proof.pass != context.pass {
                    return Err(E::VisitEvidenceMismatch);
                }
                BattlePassOperation::ShopVisit {
                    mission_id,
                    visit_count,
                    reserved: 0,
                }
            }
            BattlePass1767Intent::ClaimXp {
                mission_id,
                category,
                index,
            } => {
                if visit.is_some() {
                    return Err(E::VisitEvidenceMismatch);
                }
                let category = match category {
                    0 => MissionCategory::Daily,
                    1 => MissionCategory::Weekly,
                    2 => MissionCategory::Seasonal,
                    _ => return Err(E::Wire(WireError::InvalidBodyValue)),
                };
                BattlePassOperation::ClaimXp {
                    category,
                    mission_id,
                    index: usize::from(index),
                }
            }
        };
        let committed = self
            .service
            .apply_trusted(caller, context, operation)
            .map_err(E::Transaction)?;
        let receipt = committed.receipt();
        // The scope/version checks are in BattlePassService; also ensure the
        // actual returned mission corresponds to this operation before echoing.
        let matches = match operation {
            BattlePassOperation::ShopVisit { mission_id, .. } => {
                let state = &receipt.pass.state;
                let mut found = false;
                let mut valid = true;
                for row in state
                    .missions(MissionCategory::Daily)
                    .iter()
                    .chain(state.missions(MissionCategory::Weekly))
                    .filter(|row| row.id == mission_id)
                {
                    found = true;
                    valid &= row.count >= 1 && row.ready;
                }
                found && valid
            }
            BattlePassOperation::ClaimXp {
                category,
                mission_id,
                ..
            } => receipt
                .pass
                .state
                .missions(category)
                .iter()
                .any(|row| row.id == mission_id && row.claimed),
            BattlePassOperation::Refresh => false,
        };
        if !matches {
            return Err(E::Transaction(StoreError::CommitOutcomeUnknown.into()));
        }
        Ok(CommittedBattlePass1767 {
            committed,
            reply: BattlePass1767Reply::Accepted(request.payload()),
        })
    }
}
