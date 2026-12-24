//! C19 离线适配，完整实例/角色版本来自独立可信投影，绝不从模板code推断。
use crate::{
    ErrorCode, NativeMoveContext, NativeMoveService, NativeWearContext, NativeWearService,
};
use dof100_domain::{
    AccountId, InventoryRules, NativeMoveRequest, TITLE_ACTOR_SLOT, TITLE_ITEM, TitleBagPosition,
    TitleExchangeRequest, TrustedTitleRecordProjection, VerifiedTitleEligibility,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterVersion,
    VersionedCharacter,
};
use dof100_wire::{MoveItemspaceReply, MoveItemspaceRequest, ServerBody};

/// 必须来自可信会话已展示的同版本完整位置快照；不能用请求模板code构造或刷新到最新版本后重试。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum C19Intent {
    Bag(NativeMoveRequest),
    Title {
        request: TitleExchangeRequest,
        approval: Option<VerifiedTitleEligibility>,
    },
    /// 原版固定称号资格由实际存储状态决定；记录投影只能来自独立可信上游。
    OriginalTitle {
        request: TitleExchangeRequest,
        projection: Option<TrustedTitleRecordProjection>,
    },
}

enum TitleProof {
    Legacy(Option<VerifiedTitleEligibility>),
    Original(Option<TrustedTitleRecordProjection>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum C19Result {
    Accepted {
        body: ServerBody,
        revision: u64,
    },
    Rejected {
        body: ServerBody,
        error: ErrorCode,
    },
    /// 可能已提交，必须停止自动重试；绝不能生成成功或失败 ACK。
    CommitUnknown,
    /// 暂未支持路线，或不应由本适配器处理的输入。
    Unsupported,
}
/// 只有 C19Service 对已提交事务的 receipt 才能构造此凭据。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedC19 {
    pub(crate) character: VersionedCharacter,
    /// 称号交换后的真实背包槽；普通同背包移动为 None。
    pub(crate) title_bag_slot: Option<u16>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct C19Execution {
    result: C19Result,
    committed: Option<CommittedC19>,
}
impl C19Execution {
    pub fn result(&self) -> C19Result {
        self.result
    }
    pub fn committed(&self) -> Option<&CommittedC19> {
        self.committed.as_ref()
    }
    fn failed(result: C19Result) -> Self {
        Self {
            result,
            committed: None,
        }
    }
}
impl CommittedC19 {
    pub fn version(&self) -> CharacterVersion {
        CharacterVersion {
            owner: self.character.state.owner(),
            id: self.character.state.id(),
            revision: self.character.revision,
        }
    }
}

pub struct C19Service<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterNativeBagRepository + CharacterNativeWearRepository> C19Service<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }
    /// 仅合成离线业务入口。成功 ACK 必须来自实际完成的原子存储事务。
    pub fn execute_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: NativeMoveContext,
        wire: MoveItemspaceRequest,
        intent: C19Intent,
    ) -> C19Result {
        self.execute_with_receipt_trusted(caller, expected, context, wire, intent)
            .result()
    }
    /// 返回同次真实提交的快照供离线同步规划，绝不重新查询或重试。
    pub fn execute_with_receipt_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: NativeMoveContext,
        wire: MoveItemspaceRequest,
        intent: C19Intent,
    ) -> C19Execution {
        let reject = |error| {
            C19Execution::failed(C19Result::Rejected {
                body: ServerBody::MoveItemspace(MoveItemspaceReply::Rejected {
                    error: 2,
                    source_list: wire.source.list,
                    destination_list: wire.destination.list,
                    raw_source_code: wire.source.code,
                }),
                error,
            })
        };
        let accepted = |character: VersionedCharacter,
                        move_value,
                        destination_slot,
                        title_bag_slot| C19Execution {
            result: C19Result::Accepted {
                revision: character.revision,
                body: ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
                    source_list: wire.source.list,
                    source_slot: wire.source.slot,
                    move_value,
                    destination_list: wire.destination.list,
                    destination_slot,
                }),
            },
            committed: Some(CommittedC19 {
                character,
                title_bag_slot,
            }),
        };
        let failure = |error| {
            if error == ErrorCode::CommitOutcomeUnknown {
                C19Execution::failed(C19Result::CommitUnknown)
            } else {
                reject(error)
            }
        };
        let matches_template = |raw: Option<u32>, typed: Option<dof100_domain::ItemId>| {
            raw.map(u64::from) == typed.map(|item| item.get())
        };
        let worn = |list| matches!(list, 3 | 17);
        let from = wire.source.list;
        let to = wire.destination.list;
        let supported =
            (from == 0 && to == 0) || (from == 0 && worn(to)) || (worn(from) && to == 0);
        if !supported {
            return C19Execution::failed(C19Result::Unsupported);
        }
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return reject(ErrorCode::CharacterUnavailable);
        }
        if from == 0 && to == 0 {
            let C19Intent::Bag(request) = intent else {
                return reject(ErrorCode::InvalidCommand);
            };
            if wire.source.slot != request.source.slot
                || wire.destination.slot != request.destination.slot
                || wire.count != request.quantity
                || !matches_template(
                    wire.source.template(),
                    request.source.identity.map(|i| i.item),
                )
                || !matches_template(
                    wire.destination.template(),
                    request.destination.identity.map(|i| i.item),
                )
            {
                return reject(ErrorCode::Conflict);
            }
            return match NativeMoveService::new(self.store)
                .move_trusted(caller, expected, context, request)
            {
                Ok(receipt) => accepted(
                    receipt.character,
                    receipt.outcome.move_value,
                    receipt.outcome.destination.slot,
                    None,
                ),
                Err(error) => failure(error),
            };
        }
        let (request, proof) = match intent {
            C19Intent::Title { request, approval } => (request, TitleProof::Legacy(approval)),
            C19Intent::OriginalTitle {
                request,
                projection,
            } => (request, TitleProof::Original(projection)),
            _ => return reject(ErrorCode::InvalidCommand),
        };
        if request.actor_slot != TITLE_ACTOR_SLOT
            || wire.count != request.count
            || wire.count > 1
            || wire.source.slot == u16::MAX
        {
            return reject(ErrorCode::InvalidCommand);
        }
        let worn_first = worn(from);
        let auto = wire.destination.slot == u16::MAX;
        let wore_template = request.expected_worn.map(|x| x.item);
        // 自动位置没有客户端快照；只有真实已知称号模板可映射到唯一 Actor slot13。
        let valid = match (worn_first, auto, request.bag) {
            (true, true, TitleBagPosition::AutoUnequip) => {
                wire.source.slot == TITLE_ACTOR_SLOT
                    && matches_template(wire.source.template(), wore_template)
            }
            (false, true, TitleBagPosition::Explicit(bag)) => {
                wire.source.slot == bag.slot
                    && wire.source.template() == Some(TITLE_ITEM)
                    && matches_template(wire.source.template(), bag.identity.map(|i| i.item))
            }
            (true, false, TitleBagPosition::Explicit(bag)) => {
                wire.source.slot == TITLE_ACTOR_SLOT
                    && wire.destination.slot == bag.slot
                    && matches_template(wire.source.template(), wore_template)
                    && matches_template(wire.destination.template(), bag.identity.map(|i| i.item))
            }
            (false, false, TitleBagPosition::Explicit(bag)) => {
                wire.destination.slot == TITLE_ACTOR_SLOT
                    && wire.source.slot == bag.slot
                    && matches_template(wire.source.template(), bag.identity.map(|i| i.item))
                    && matches_template(wire.destination.template(), wore_template)
            }
            _ => false,
        };
        if !valid {
            return reject(ErrorCode::Conflict);
        }
        let service = NativeWearService::new(self.store, self.rules);
        let wear_context = NativeWearContext {
            owner: context.owner,
            character: context.character,
        };
        let exchange = match proof {
            TitleProof::Legacy(approval) => {
                service.exchange_trusted(caller, expected, wear_context, request, approval)
            }
            TitleProof::Original(projection) => service.exchange_original_trusted(
                caller,
                expected,
                wear_context,
                request,
                projection,
            ),
        };
        match exchange {
            Ok(receipt) => accepted(
                receipt.character,
                1,
                if worn_first {
                    receipt.outcome.bag.slot
                } else {
                    receipt.outcome.actor_slot
                },
                Some(receipt.outcome.bag.slot),
            ),
            Err(error) => failure(error),
        }
    }
}
