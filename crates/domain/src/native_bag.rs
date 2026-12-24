//! 持久原生槽状态，仅支持已核对的普通赛丽亚物品子集。
use crate::{
    COLORLESS_ITEM, COLORLESS_SLOT, Character, Inventory, ItemId, NativeBagView, NativeStack,
    SeriaOffer, SeriaSlotPlan, SeriaTab,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    num::NonZeroU64,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeBagError {
    AlreadyInitialized,
    MissingState,
    InvalidExpansion,
    InvalidSlot,
    UnsupportedItem,
    InvalidQuantity,
    DuplicateSlot,
    DuplicateLock,
    InvalidInstance,
    InstanceOverflow,
    QuantityMismatch,
    ViewMismatch,
}
impl fmt::Display for NativeBagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native bag: {self:?}")
    }
}
impl Error for NativeBagError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipmentInstance {
    pub slot: u16,
    /// 本地角色范围内独立持久 ID，不是原客户端装备实例号。
    pub id: NonZeroU64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeBagState {
    extra_slots: u16,
    stacks: Vec<NativeStack>,
    locked: BTreeSet<u16>,
    equipment: BTreeMap<u16, NonZeroU64>,
    next_instance: NonZeroU64,
}
impl NativeBagState {
    /// 仅空聚合背包的合成新角色可显式初始化为空槽。
    pub fn empty() -> Self {
        Self {
            extra_slots: 0,
            stacks: vec![],
            locked: BTreeSet::new(),
            equipment: BTreeMap::new(),
            next_instance: NonZeroU64::MIN,
        }
    }
    /// 可信完整槽恢复，拒绝未知物品、错位、超栈、丢失/重复实例或锁。
    /// 旧聚合记录无权自动推断槽位、锁或实例。
    pub fn restore(
        extra_slots: u16,
        stacks: Vec<NativeStack>,
        locks: impl IntoIterator<Item = u16>,
        instances: impl IntoIterator<Item = EquipmentInstance>,
        next_instance: NonZeroU64,
    ) -> Result<Self, NativeBagError> {
        if !matches!(extra_slots, 0 | 8 | 16 | 24) {
            return Err(NativeBagError::InvalidExpansion);
        }
        let mut occupied = BTreeSet::new();
        let mut equipment_slots = BTreeSet::new();
        for stack in &stacks {
            if !occupied.insert(stack.slot) {
                return Err(NativeBagError::DuplicateSlot);
            }
            let id =
                u32::try_from(stack.item.get()).map_err(|_| NativeBagError::UnsupportedItem)?;
            let (tab, cap) = if id == COLORLESS_ITEM {
                (SeriaTab::FixedCube(COLORLESS_SLOT), i32::MAX as u64)
            } else {
                let offer = SeriaOffer::lookup(id).map_err(|_| NativeBagError::UnsupportedItem)?;
                (offer.tab, offer.stack_limit)
            };
            if stack.quantity == 0 || stack.quantity > cap {
                return Err(NativeBagError::InvalidQuantity);
            }
            if !legal_for_tab(tab, extra_slots, stack.slot) {
                return Err(NativeBagError::InvalidSlot);
            }
            if tab == SeriaTab::Equipment {
                equipment_slots.insert(stack.slot);
            }
        }
        let mut locked = BTreeSet::new();
        for slot in locks {
            if !valid_slot(extra_slots, slot) {
                return Err(NativeBagError::InvalidSlot);
            }
            if !locked.insert(slot) {
                return Err(NativeBagError::DuplicateLock);
            }
        }
        let mut equipment = BTreeMap::new();
        let mut used = BTreeSet::new();
        for instance in instances {
            if !equipment_slots.contains(&instance.slot)
                || instance.id >= next_instance
                || !used.insert(instance.id)
                || equipment.insert(instance.slot, instance.id).is_some()
            {
                return Err(NativeBagError::InvalidInstance);
            }
        }
        if equipment.len() != equipment_slots.len() {
            return Err(NativeBagError::InvalidInstance);
        }
        Ok(Self {
            extra_slots,
            stacks,
            locked,
            equipment,
            next_instance,
        })
    }
    pub fn extra_slots(&self) -> u16 {
        self.extra_slots
    }
    pub fn stacks(&self) -> &[NativeStack] {
        &self.stacks
    }
    pub fn locked_slots(&self) -> impl Iterator<Item = u16> + '_ {
        self.locked.iter().copied()
    }
    pub fn equipment_instances(&self) -> impl Iterator<Item = EquipmentInstance> + '_ {
        self.equipment
            .iter()
            .map(|(&slot, &id)| EquipmentInstance { slot, id })
    }
    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }
    pub fn verify_inventory(&self, inventory: &Inventory) -> Result<(), NativeBagError> {
        let mut counts = BTreeMap::<ItemId, u64>::new();
        for stack in &self.stacks {
            let count = counts.entry(stack.item).or_default();
            *count = count
                .checked_add(stack.quantity)
                .ok_or(NativeBagError::QuantityMismatch)?;
        }
        if counts != inventory.counts().collect() {
            return Err(NativeBagError::QuantityMismatch);
        }
        Ok(())
    }
    pub fn view(
        &self,
        character: &Character,
        revision: u64,
    ) -> Result<NativeBagView, NativeBagError> {
        self.verify_inventory(character.inventory())?;
        NativeBagView::new(
            character.owner(),
            character.id(),
            revision,
            self.extra_slots,
            self.stacks.clone(),
            self.locked_slots(),
        )
        .map_err(|_| NativeBagError::ViewMismatch)
    }
    pub(crate) fn verify_view(
        &self,
        character: &Character,
        view: &NativeBagView,
    ) -> Result<(), NativeBagError> {
        if self.view(character, view.revision())? != *view {
            return Err(NativeBagError::ViewMismatch);
        }
        Ok(())
    }
    fn set_lock(&mut self, slot: u16, locked: bool) -> Result<bool, NativeBagError> {
        if !valid_slot(self.extra_slots, slot) {
            return Err(NativeBagError::InvalidSlot);
        }
        Ok(if locked {
            self.locked.insert(slot)
        } else {
            self.locked.remove(&slot)
        })
    }
    pub(crate) fn apply_seria_plan(
        &self,
        plan: &SeriaSlotPlan,
        inventory: &Inventory,
    ) -> Result<Self, NativeBagError> {
        let mut instances: Vec<_> = self.equipment_instances().collect();
        let mut next = self.next_instance;
        if plan.offer.tab == SeriaTab::Equipment {
            instances.push(EquipmentInstance {
                slot: plan.gained.slot,
                id: next,
            });
            next = NonZeroU64::new(
                next.get()
                    .checked_add(1)
                    .ok_or(NativeBagError::InstanceOverflow)?,
            )
            .ok_or(NativeBagError::InstanceOverflow)?;
        }
        let next = Self::restore(
            self.extra_slots,
            plan.projected_stacks.clone(),
            self.locked_slots(),
            instances,
            next,
        )?;
        next.verify_inventory(inventory)?;
        Ok(next)
    }
}
fn legal_for_tab(tab: SeriaTab, extra: u16, slot: u16) -> bool {
    match tab {
        SeriaTab::FixedCube(fixed) => slot == fixed,
        SeriaTab::Consumable => (3..=8).contains(&slot) || (65..=96 + extra).contains(&slot),
        SeriaTab::Material => (121..=152 + extra).contains(&slot),
        SeriaTab::Equipment => (9..=40 + extra).contains(&slot),
    }
}
fn valid_slot(extra: u16, slot: u16) -> bool {
    (363..=367).contains(&slot)
        || [
            SeriaTab::Consumable,
            SeriaTab::Material,
            SeriaTab::Equipment,
        ]
        .into_iter()
        .any(|tab| legal_for_tab(tab, extra, slot))
}
impl Character {
    pub fn native_bag(&self) -> Option<&NativeBagState> {
        self.native_bag.as_ref()
    }
    /// 只能可信初始化一次；任何欠缺或不同聚合数量都拒绝。
    pub fn initialize_native_bag(&mut self, state: NativeBagState) -> Result<(), NativeBagError> {
        if self.native_bag.is_some() {
            return Err(NativeBagError::AlreadyInitialized);
        }
        state.verify_inventory(&self.inventory)?;
        self.native_bag = Some(state);
        Ok(())
    }
    pub fn set_native_slot_lock(
        &mut self,
        slot: u16,
        locked: bool,
    ) -> Result<bool, NativeBagError> {
        self.native_bag
            .as_mut()
            .ok_or(NativeBagError::MissingState)?
            .set_lock(slot, locked)
    }
}
