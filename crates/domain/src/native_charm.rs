//! 原版纹章的独立袋位领域合同，仅用于可信完整的合成投影。
//! 不接入 NativeBagState、已有 C19、穿戴、分解、存档或网络；未知属性不能默认零。
use crate::{ItemId, NativeMoveRequest, NativeSlotIdentity};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

pub const NATIVE_CHARM_IDS: [u32; 13] = [
    400360007, 400360011, 400360012, 400360018, 400360019, 400360020, 400360021,
    400360022, 400360023, 400360024, 400360025, 400360026, 400360027,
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

/// 非生产态：调用方需明确投影所有纹章、其他占用格、锁及独立编号。
/// 其他类型只作为阻挡，不提供内容或属性的猜测。不会进入 Character 持久状态。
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
