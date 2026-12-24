//! 原版纹章限定同背包交换。可信完整投影和持久槽候选共用原规则。
//! 不接入普通 C19、穿戴、分解或网络；未知属性不能默认零。
use crate::{ItemId, NativeMoveRequest, NativeSlotIdentity};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

pub const NATIVE_CHARM_IDS: [u32; 13] = [
    400360007, 400360011, 400360012, 400360018, 400360019, 400360020, 400360021, 400360022,
    400360023, 400360024, 400360025, 400360026, 400360027,
];

pub fn is_native_charm(item: ItemId) -> bool {
    u32::try_from(item.get())
        .ok()
        .is_some_and(|id| NATIVE_CHARM_IDS.contains(&id))
}

pub fn charm_slot_allowed(extra: u16, slot: u16) -> bool {
    matches!(extra, 0 | 8 | 16 | 24)
        && ((3..=8).contains(&slot) || (9..=40 + extra).contains(&slot))
}

/// 缺字段不等于明确不存在；真实耐久和装备属性保存尚未实现。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharmRecordEvidence {
    Unknown,
    PresentUnsupported,
    ConfirmedAbsent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharmSlot {
    pub identity: NativeSlotIdentity,
    pub records: CharmRecordEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharmPlanError {
    InvalidExpansion,
    InvalidSlot,
    UnsupportedItem,
    InvalidQuantity,
    InvalidInstance,
    DuplicateSlot,
    DuplicateLock,
    SameSlot,
    LockedSlot,
    OccupiedByUnsupportedItem,
    IdentityMismatch,
    EmptySlots,
    RecordScopeRequired,
}

/// 调用方需明确投影所有纹章、其他占用格、锁及独立编号。
/// 其他类型只作为阻挡；本投影自身不修改 Character。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CharmBagProjection {
    extra: u16,
    charms: BTreeMap<u16, CharmSlot>,
    other_occupied: BTreeSet<u16>,
    locks: BTreeSet<u16>,
    next_instance: NonZeroU64,
}

impl CharmBagProjection {
    pub fn new(
        extra: u16,
        charms: impl IntoIterator<Item = (u16, CharmSlot)>,
        other_occupied: impl IntoIterator<Item = u16>,
        locks: impl IntoIterator<Item = u16>,
        next_instance: NonZeroU64,
    ) -> Result<Self, CharmPlanError> {
        use CharmPlanError as E;
        if !matches!(extra, 0 | 8 | 16 | 24) {
            return Err(E::InvalidExpansion);
        }
        let mut entries = BTreeMap::new();
        let mut ids = BTreeSet::new();
        for (slot, charm) in charms {
            if !charm_slot_allowed(extra, slot) {
                return Err(E::InvalidSlot);
            }
            if !is_native_charm(charm.identity.item) {
                return Err(E::UnsupportedItem);
            }
            if charm.identity.quantity != 1 {
                return Err(E::InvalidQuantity);
            }
            let id = charm.identity.instance.ok_or(E::InvalidInstance)?;
            if id >= next_instance || !ids.insert(id) {
                return Err(E::InvalidInstance);
            }
            if entries.insert(slot, charm).is_some() {
                return Err(E::DuplicateSlot);
            }
        }
        let mut other = BTreeSet::new();
        for slot in other_occupied {
            if !charm_slot_allowed(extra, slot) {
                return Err(E::InvalidSlot);
            }
            if entries.contains_key(&slot) || !other.insert(slot) {
                return Err(E::DuplicateSlot);
            }
        }
        let mut locked = BTreeSet::new();
        for slot in locks {
            if !charm_slot_allowed(extra, slot) {
                return Err(E::InvalidSlot);
            }
            if !locked.insert(slot) {
                return Err(E::DuplicateLock);
            }
        }
        Ok(Self {
            extra,
            charms: entries,
            other_occupied: other,
            locks: locked,
            next_instance,
        })
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }

    pub fn charm_at(&self, slot: u16) -> Option<CharmSlot> {
        self.charms.get(&slot).copied()
    }

    pub fn plan_exchange(&self, request: NativeMoveRequest) -> Result<Self, CharmPlanError> {
        use CharmPlanError as E;
        let from = request.source.slot;
        let to = request.destination.slot;
        if from == to {
            return Err(E::SameSlot);
        }
        if !charm_slot_allowed(self.extra, from) || !charm_slot_allowed(self.extra, to) {
            return Err(E::InvalidSlot);
        }
        if self.locks.contains(&from) || self.locks.contains(&to) {
            return Err(E::LockedSlot);
        }
        if self.other_occupied.contains(&from) || self.other_occupied.contains(&to) {
            return Err(E::OccupiedByUnsupportedItem);
        }
        let source = self.charm_at(from);
        let destination = self.charm_at(to);
        if source.map(|c| c.identity) != request.source.identity
            || destination.map(|c| c.identity) != request.destination.identity
        {
            return Err(E::IdentityMismatch);
        }
        if source.is_none() && destination.is_none() {
            return Err(E::EmptySlots);
        }
        if request.quantity > 1 {
            return Err(E::InvalidQuantity);
        }
        if source
            .into_iter()
            .chain(destination)
            .any(|charm| charm.records != CharmRecordEvidence::ConfirmedAbsent)
        {
            return Err(E::RecordScopeRequired);
        }
        // 独立实例整件互换，不做叠放、不重新分配编号、不改变数量或锁。
        let mut next = self.clone();
        next.charms.remove(&from);
        next.charms.remove(&to);
        if let Some(charm) = source {
            next.charms.insert(to, charm);
        }
        if let Some(charm) = destination {
            next.charms.insert(from, charm);
        }
        Ok(next)
    }
}

/// The host must independently verify the two affected original instances and
/// that neither has unmodeled equipment/skill-switch records. This is not a
/// permission token, cannot be derived from a client request or V4 omissions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedCharmMoveEvidence {
    pub owner: crate::AccountId,
    pub character: crate::CharacterId,
    pub revision: u64,
    pub source: crate::ExpectedNativeSlot,
    pub destination: crate::ExpectedNativeSlot,
    pub equipment_records: CharmRecordEvidence,
    pub skill_switch_records: CharmRecordEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharmMoveError {
    MissingState,
    ScopeMismatch,
    Plan(CharmPlanError),
    Bag(crate::NativeBagError),
    Wear(crate::NativeWearError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharmMoveOutcome {
    pub source: crate::ExpectedNativeSlot,
    pub destination: crate::ExpectedNativeSlot,
}

impl crate::Character {
    /// Only a scoped, independently verified native same-bag charm exchange.
    /// Never creates, consumes, equips, or alters an equipment instance.
    pub fn exchange_native_charm(
        &mut self,
        revision: u64,
        request: NativeMoveRequest,
        evidence: Option<TrustedCharmMoveEvidence>,
    ) -> Result<CharmMoveOutcome, CharmMoveError> {
        use CharmMoveError as E;
        let evidence = evidence.ok_or(E::Plan(CharmPlanError::RecordScopeRequired))?;
        if evidence.owner != self.owner()
            || evidence.character != self.id()
            || evidence.revision != revision
            || evidence.source != request.source
            || evidence.destination != request.destination
        {
            return Err(E::ScopeMismatch);
        }
        if evidence.equipment_records != CharmRecordEvidence::ConfirmedAbsent
            || evidence.skill_switch_records != CharmRecordEvidence::ConfirmedAbsent
        {
            return Err(E::Plan(CharmPlanError::RecordScopeRequired));
        }
        let bag = self.native_bag().ok_or(E::MissingState)?;
        let wear = self.native_wear().ok_or(E::MissingState)?;
        bag.verify_inventory(self.inventory()).map_err(E::Bag)?;
        wear.verify_bag(bag).map_err(E::Wear)?;
        let from = request.source.slot;
        let to = request.destination.slot;
        for position in [request.source, request.destination] {
            if bag.slot_identity(position.slot) != position.identity {
                return Err(E::Plan(CharmPlanError::IdentityMismatch));
            }
        }

        // Project the actual persisted bag, never caller-provided item counts or locks.
        // Unaffected charm record state stays unknown, not falsely confirmed absent.
        let mut charms = Vec::new();
        let mut other = Vec::new();
        for stack in bag.stacks() {
            if charm_slot_allowed(bag.extra_slots(), stack.slot) {
                if is_native_charm(stack.item) {
                    let identity = bag.slot_identity(stack.slot).ok_or(E::MissingState)?;
                    charms.push((
                        stack.slot,
                        CharmSlot {
                            identity,
                            records: if [from, to].contains(&stack.slot) {
                                CharmRecordEvidence::ConfirmedAbsent
                            } else {
                                CharmRecordEvidence::Unknown
                            },
                        },
                    ));
                } else {
                    other.push(stack.slot);
                }
            }
        }
        let projection = CharmBagProjection::new(
            bag.extra_slots(),
            charms,
            other,
            bag.locked_slots()
                .filter(|slot| charm_slot_allowed(bag.extra_slots(), *slot)),
            bag.next_instance(),
        )
        .map_err(E::Plan)?;
        let planned = projection.plan_exchange(request).map_err(E::Plan)?;

        let swap = |slot| {
            if slot == from {
                to
            } else if slot == to {
                from
            } else {
                slot
            }
        };
        // Keep saved row order. Change only occupied positions of the two verified
        // instances, retaining all unrelated rows, locks and allocation cursor.
        let stacks = bag
            .stacks()
            .iter()
            .map(|stack| crate::NativeStack {
                slot: swap(stack.slot),
                ..*stack
            })
            .collect();
        let instances = bag
            .equipment_instances()
            .map(|instance| crate::EquipmentInstance {
                slot: swap(instance.slot),
                ..instance
            });
        let next = crate::NativeBagState::restore(
            bag.extra_slots(),
            stacks,
            bag.locked_slots(),
            instances,
            bag.next_instance(),
        )
        .map_err(E::Bag)?;
        next.verify_inventory(self.inventory()).map_err(E::Bag)?;
        wear.verify_bag(&next).map_err(E::Wear)?;
        for slot in [from, to] {
            if next.slot_identity(slot) != planned.charm_at(slot).map(|charm| charm.identity) {
                return Err(E::Plan(CharmPlanError::IdentityMismatch));
            }
        }
        let outcome = CharmMoveOutcome {
            source: crate::ExpectedNativeSlot {
                slot: from,
                identity: next.slot_identity(from),
            },
            destination: crate::ExpectedNativeSlot {
                slot: to,
                identity: next.slot_identity(to),
            },
        };
        self.native_bag = Some(next);
        Ok(outcome)
    }
}
