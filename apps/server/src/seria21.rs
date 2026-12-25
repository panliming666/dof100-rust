//! 原版普通赛丽亚 C21 的可信提交与离线成功 body 规划。
//! 不实施身份认证、真实宿主接线或网络。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, ExpectedNativeSlot, InventoryRules, NativeBagError, NativeBagState,
    NativeSlotIdentity, SeriaRoom, SeriaShopError, SeriaSlotPlan,
    content_stage::ProgressionPolicy, native_stage_manifest::StageManifest,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, SeriaTransactionError, VersionedCharacter,
};
use dof100_wire::{InventoryRow153, Seria21Accepted, Seria21Reply, Seria21Request, WireError};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seria21Phase {
    Town,
    Other,
    Unknown,
}
/// 必须由独立可信宿主从当前选角、场景和普通商店位置提供；不从请求反序列化。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Seria21Context {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
    pub phase: Seria21Phase,
    pub room: SeriaRoom,
}

/// 同一真实购买候选中发生变化的一个原生槽，保留完整旧/新身份。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Seria21BagChange {
    pub before: ExpectedNativeSlot,
    pub after: ExpectedNativeSlot,
}

/// 只能由本服务的精确候选 CAS 成功返回。旧公开 SeriaPurchaseReceipt 不能构造此值。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedSeria21 {
    character: VersionedCharacter,
    plan: SeriaSlotPlan,
    before_version: CharacterVersion,
    bag_changes: Vec<Seria21BagChange>,
}
impl CommittedSeria21 {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn plan(&self) -> &SeriaSlotPlan {
        &self.plan
    }
    pub fn before_version(&self) -> CharacterVersion {
        self.before_version
    }
    pub fn bag_changes(&self) -> &[Seria21BagChange] {
        &self.bag_changes
    }
}

/// 原版点券数和143B属性必须显式来自可信同提交版本、同实际完整原生槽身份。
/// 当前 Rust 没有真实属性/Cera 数据源，不默认零，不接受客户端自报。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedSeria21Projection {
    pub version: CharacterVersion,
    pub position: ExpectedNativeSlot,
    pub cera: u32,
    pub opaque: [u8; 143],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seria21ProjectionError {
    MissingProjection,
    VersionMismatch,
    IdentityMismatch,
    ValueOverflow,
    Wire(WireError),
}

impl CommittedSeria21 {
    pub fn plan_reply(
        &self,
        projection: Option<&TrustedSeria21Projection>,
    ) -> Result<Seria21Reply, Seria21ProjectionError> {
        use Seria21ProjectionError as E;
        let p = projection.ok_or(E::MissingProjection)?;
        let version = CharacterVersion {
            owner: self.character.state.owner(),
            id: self.character.state.id(),
            revision: self.character.revision,
        };
        if p.version != version {
            return Err(E::VersionMismatch);
        }
        let bag = self
            .character
            .state
            .native_bag()
            .ok_or(E::IdentityMismatch)?;
        let stack = self.plan.gained;
        let actual = bag.slot_identity(stack.slot).ok_or(E::IdentityMismatch)?;
        if p.position.slot != stack.slot
            || p.position.identity != Some(actual)
            || !bag.stacks().contains(&stack)
            || stack.item.get() != u64::from(self.plan.offer.item)
            || stack.quantity < u64::from(self.plan.purchased)
        {
            return Err(E::IdentityMismatch);
        }
        let gold = u32::try_from(self.character.state.gold()).map_err(|_| E::ValueOverflow)?;
        // C21使用保存后的总栈，不是本次购买数量。这一点与C25不同。
        let reward = InventoryRow153 {
            slot: stack.slot,
            template: u32::try_from(stack.item.get()).map_err(|_| E::ValueOverflow)?,
            quantity: u32::try_from(stack.quantity).map_err(|_| E::ValueOverflow)?,
            attributes: p.opaque,
        };
        Ok(Seria21Reply::Accepted(
            Seria21Accepted::new(gold, p.cera, reward).map_err(E::Wire)?,
        ))
    }
}

fn slot_identities(bag: &NativeBagState) -> BTreeMap<u16, NativeSlotIdentity> {
    let instances: BTreeMap<_, _> = bag
        .equipment_instances()
        .map(|instance| (instance.slot, instance.id))
        .collect();
    bag.stacks()
        .iter()
        .map(|stack| {
            (
                stack.slot,
                NativeSlotIdentity {
                    item: stack.item,
                    quantity: stack.quantity,
                    instance: instances.get(&stack.slot).copied(),
                },
            )
        })
        .collect()
}

pub struct Seria21Service<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterRepository> Seria21Service<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }
    /// 单次 owner scoped load + 完整候选 CAS；仓储未知结果不重试。
    /// 已有通用/原生购买题型接口保持不变。
    pub fn buy_trusted(
        &self,
        caller: AccountId,
        context: Seria21Context,
        request: Seria21Request,
    ) -> Result<CommittedSeria21, ErrorCode> {
        // Historical CN100 trusted entry; not a lower-stage runtime adapter.
        self.buy_with_stage(
            caller,
            context,
            request,
            ProgressionPolicy::default(),
            &StageManifest::default(),
        )
    }

    /// Trusted service construction only. The policy and validated manifest
    /// are immutable for the lifetime of the service. The caller must obtain
    /// the authoritative realm stage independently; this is not host admission.
    pub fn with_stage(
        store: &'a R,
        rules: &'a InventoryRules,
        policy: ProgressionPolicy,
        manifest: &'a StageManifest,
    ) -> StagedSeria21Service<'a, R> {
        StagedSeria21Service {
            service: Self::new(store, rules),
            policy,
            manifest,
        }
    }

    fn buy_with_stage(
        &self,
        caller: AccountId,
        context: Seria21Context,
        request: Seria21Request,
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<CommittedSeria21, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        if context.phase != Seria21Phase::Town || !context.room.ordinary() {
            return Err(ErrorCode::EligibilityRequired);
        }
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        if current.state.gold() > i32::MAX as u64 {
            return Err(ErrorCode::Overflow);
        }
        let bag = current.state.native_bag().ok_or(ErrorCode::Unavailable)?;
        if let Some(wear) = current.state.native_wear() {
            wear.verify_bag(bag)
                .map_err(|_| ErrorCode::InvalidCommand)?;
        }
        let view = bag
            .view(&current.state, current.revision)
            .map_err(|e: NativeBagError| {
                ErrorCode::from(SeriaTransactionError::Domain(SeriaShopError::Native(e)))
            })?;
        let mut replacement = current.state.clone();
        let plan = replacement
            .buy_seria_quantity_with_stage(
                self.rules,
                context.room,
                &view,
                request.item,
                request.quantity,
                policy,
                manifest,
            )
            .map_err(|e| ErrorCode::from(SeriaTransactionError::Domain(e)))?;
        let bag = replacement.native_bag().ok_or(ErrorCode::Unavailable)?;
        if !bag.stacks().contains(&plan.gained) {
            return Err(ErrorCode::InvalidCommand);
        }
        if let Some(wear) = replacement.native_wear() {
            wear.verify_bag(bag)
                .map_err(|_| ErrorCode::InvalidCommand)?;
        }
        // Compare actual pre-CAS role and complete validated candidate, not a
        // reconstruction from the purchase quantity or client-supplied slots.
        let old_bag = current.state.native_bag().ok_or(ErrorCode::Unavailable)?;
        let before_slots = slot_identities(old_bag);
        let after_slots = slot_identities(bag);
        let slots: BTreeSet<_> = before_slots
            .keys()
            .chain(after_slots.keys())
            .copied()
            .collect();
        let bag_changes: Vec<_> = slots
            .into_iter()
            .filter_map(|slot| {
                let before = ExpectedNativeSlot {
                    slot,
                    identity: before_slots.get(&slot).copied(),
                };
                let after = ExpectedNativeSlot {
                    slot,
                    identity: after_slots.get(&slot).copied(),
                };
                (before != after).then_some(Seria21BagChange { before, after })
            })
            .collect();
        if bag_changes.is_empty() {
            return Err(ErrorCode::InvalidCommand);
        }
        let next = current.checked_replacement(expected.revision, replacement)?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedSeria21 {
            character: saved,
            plan,
            before_version: expected,
            bag_changes,
        })
    }
}

/// Stage-bound typed C21 service for a trusted caller. No request or context
/// field selects a stage, and this type exposes no legacy purchase method.
pub struct StagedSeria21Service<'a, R> {
    service: Seria21Service<'a, R>,
    policy: ProgressionPolicy,
    manifest: &'a StageManifest,
}

impl<R: CharacterRepository> StagedSeria21Service<'_, R> {
    pub fn buy_trusted(
        &self,
        caller: AccountId,
        context: Seria21Context,
        request: Seria21Request,
    ) -> Result<CommittedSeria21, ErrorCode> {
        self.service
            .buy_with_stage(caller, context, request, self.policy, self.manifest)
    }
}
