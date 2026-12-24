//! 限定原生纹章 C19 0->0 离线适配。普通 C19 路由保持拒绝纹章。
use crate::{
    CommittedCharmMove, ErrorCode, InventorySyncError, NativeCharmService,
    TrustedInventoryProjection, inventory_sync::plan_main_bag,
};
use dof100_domain::native_charm::TrustedCharmMoveEvidence;
use dof100_domain::{AccountId, ExpectedNativeSlot, NativeMoveRequest};
use dof100_storage::{CharacterRepository, CharacterVersion};
use dof100_wire::{InventoryNotification, MoveItemspaceReply, MoveItemspaceRequest, ServerBody};

/// 可信宿主独立验证当前选角；原始 C19 actor/code 不是身份或实例授权。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharmC19Context {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
}

/// 仅实际 NativeCharmService 已提交且两侧原身份互换严格核实后构造。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedCharmC19 {
    receipt: CommittedCharmMove,
    ack: ServerBody,
}
impl CommittedCharmC19 {
    pub fn receipt(&self) -> &CommittedCharmMove {
        &self.receipt
    }
    pub fn ack(&self) -> ServerBody {
        self.ack
    }
    /// 同次真实已提交主背包，要求完整可信同版本钱包和每槽属性。
    /// 不提供真实 N2、穿戴 N13 或网络发送。
    pub fn plan_main_sync(
        &self,
        projection: Option<&TrustedInventoryProjection>,
    ) -> Result<InventoryNotification, InventorySyncError> {
        use InventorySyncError as E;
        let p = projection.ok_or(E::IncompleteProjection)?;
        let result = plan_main_bag(self.receipt.character(), p)?;
        if p.worn_title.is_some() {
            return Err(E::IdentityMismatch);
        }
        Ok(result)
    }
}

pub struct CharmC19Service<'a, R> {
    store: &'a R,
}
impl<'a, R: CharacterRepository> CharmC19Service<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }
    /// 仅已独立授权的原始0->0同背包请求；不推断模板对应独立实例。
    /// 错误独立返回，不把未知提交映射为失败ACK，也不自动重试。
    pub fn execute_trusted(
        &self,
        caller: AccountId,
        context: CharmC19Context,
        wire: MoveItemspaceRequest,
        request: NativeMoveRequest,
        evidence: Option<TrustedCharmMoveEvidence>,
    ) -> Result<CommittedCharmC19, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        let matches_code = |raw: Option<u32>, position: ExpectedNativeSlot| {
            raw.map(u64::from) == position.identity.map(|i| i.item.get())
        };
        if wire.source.list != 0
            || wire.destination.list != 0
            || wire.source.slot != request.source.slot
            || wire.destination.slot != request.destination.slot
            || wire.count != request.quantity
            || wire.count > 1
            || !matches_code(wire.source.template(), request.source)
            || !matches_code(wire.destination.template(), request.destination)
        {
            return Err(ErrorCode::InvalidCommand);
        }
        let receipt = NativeCharmService::new(self.store)
            .exchange_trusted(caller, expected, request, evidence)?;
        let saved = receipt.character();
        let outcome = receipt.outcome();
        let source = ExpectedNativeSlot {
            slot: request.source.slot,
            identity: request.destination.identity,
        };
        let destination = ExpectedNativeSlot {
            slot: request.destination.slot,
            identity: request.source.identity,
        };
        let bag = saved
            .state
            .native_bag()
            .ok_or(ErrorCode::CommitOutcomeUnknown)?;
        if saved.state.owner() != caller
            || saved.state.id() != expected.id
            || Some(saved.revision) != expected.revision.checked_add(1)
            || outcome.source != source
            || outcome.destination != destination
            || bag.slot_identity(source.slot) != source.identity
            || bag.slot_identity(destination.slot) != destination.identity
        {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        // 原版个体装备互换：原目标有物品时回0，否则回原请求count。
        let move_value = if request.destination.identity.is_some() {
            0
        } else {
            wire.count
        };
        let ack = ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: source.slot,
            move_value,
            destination_list: 0,
            destination_slot: destination.slot,
        });
        Ok(CommittedCharmC19 { receipt, ack })
    }
}
