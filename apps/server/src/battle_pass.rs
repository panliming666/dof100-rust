//! 可信选角的普通战令任务 XP 服务；不实施客户端认证、协议或物品发放。
use dof100_domain::{AccountId, battle_pass::BattlePassContext};
use dof100_storage::{
    AccountBattlePassRepository, BattlePassOperation, BattlePassReceipt, BattlePassRequest,
    BattlePassTransactionError, BattlePassVersion, CharacterVersion, StoreError,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedBattlePassContext {
    pub selected: Option<CharacterVersion>,
    pub pass: BattlePassVersion,
    pub current_player: bool,
    pub town: bool,
    pub activity_2520_open: bool,
    pub unix_seconds: i64,
}

/// 只有可信仓储返回相符的双版本状态才产生此凭据；不是网络成功 ACK。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedBattlePass(BattlePassReceipt);
impl CommittedBattlePass {
    pub fn receipt(&self) -> &BattlePassReceipt {
        &self.0
    }
}

pub struct BattlePassService<'a, R> {
    store: &'a R,
}
impl<'a, R: AccountBattlePassRepository> BattlePassService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// context、时钟、活动状态、商城到访必须出自可信宿主而非客户端自报。
    /// 任一失败均不重试；未提供真实宿主或数据库接入。
    pub fn apply_trusted(
        &self,
        caller: AccountId,
        context: TrustedBattlePassContext,
        operation: BattlePassOperation,
    ) -> Result<CommittedBattlePass, BattlePassTransactionError> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player && context.pass.owner == caller)
            .ok_or(StoreError::NotFound)?;
        if !context.town || !context.activity_2520_open {
            return Err(dof100_domain::battle_pass::BattlePassError::Inactive.into());
        }
        let receipt = self.store.apply_battle_pass(BattlePassRequest {
            character: expected,
            pass: context.pass,
            context: BattlePassContext {
                owner: caller,
                unix_seconds: context.unix_seconds,
                activity_open: true,
            },
            operation,
        })?;
        let increment = u64::from(receipt.changed);
        let claim_matches = match (operation, receipt.claim) {
            (BattlePassOperation::ClaimXp { .. }, Some(claim)) => {
                receipt.changed
                    && claim.level == receipt.pass.state.level()
                    && claim.experience == receipt.pass.state.experience()
            }
            (BattlePassOperation::Refresh | BattlePassOperation::ShopVisit { .. }, None) => true,
            _ => false,
        };
        if receipt.character.state.owner() != caller
            || receipt.character.state.id() != expected.id
            || receipt.pass.state.owner() != caller
            || expected.revision.checked_add(increment) != Some(receipt.character.revision)
            || context.pass.revision.checked_add(increment) != Some(receipt.pass.revision)
            || !claim_matches
        {
            return Err(StoreError::CommitOutcomeUnknown.into());
        }
        Ok(CommittedBattlePass(receipt))
    }
}
