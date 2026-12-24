//! 持久原生槽状态，仅支持已核对的赛丽亚、晶块、C25材料及受控纹章实例。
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
    SameSlot,
    EmptySlots,
    IdentityMismatch,
    LockedSlot,
    DifferentItems,
    StackLimit,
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
            let (tab, cap) = known_native_item_rule(stack.item)?;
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
// 原版已证白名单分类集中在同一处，恢复与移动共用；非本切片模板仍拒绝。
fn known_native_item_rule(item: ItemId) -> Result<(SeriaTab, u64), NativeBagError> {
    let id = u32::try_from(item.get()).map_err(|_| NativeBagError::UnsupportedItem)?;
    if id == COLORLESS_ITEM {
        return Ok((SeriaTab::FixedCube(COLORLESS_SLOT), i32::MAX as u64));
    }
    if let Some(cap) = crate::roger_material_stack_limit(id) {
        return Ok((SeriaTab::Material, cap));
    }
    // 仅用于已知持久实例的恢复；普通移动仍明确拒绝这类物品。
    if crate::native_charm::is_native_charm(item) {
        return Ok((SeriaTab::Equipment, 1));
    }
    let offer = SeriaOffer::lookup(id).map_err(|_| NativeBagError::UnsupportedItem)?;
    Ok((offer.tab, offer.stack_limit))
}
fn legal_for_tab(tab: SeriaTab, extra: u16, slot: u16) -> bool {
    match tab {
        SeriaTab::FixedCube(fixed) => slot == fixed,
        SeriaTab::Consumable => (3..=8).contains(&slot) || (65..=96 + extra).contains(&slot),
        SeriaTab::Material => (121..=152 + extra).contains(&slot),
        SeriaTab::Equipment => (3..=8).contains(&slot) || (9..=40 + extra).contains(&slot),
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

/// 预期槽完整身份，装备必须携带独立的角色本地实例标识。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSlotIdentity {
    pub item: ItemId,
    pub quantity: u64,
    pub instance: Option<NonZeroU64>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpectedNativeSlot {
    pub slot: u16,
    pub identity: Option<NativeSlotIdentity>,
}
/// 普通同背包移动合同，数量0表示整栈互换/移位。
/// 不包含原版C19消息、跨仓库或装备穿戴操作。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMoveRequest {
    pub source: ExpectedNativeSlot,
    pub destination: ExpectedNativeSlot,
    pub quantity: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMoveOutcome {
    pub source: ExpectedNativeSlot,
    pub destination: ExpectedNativeSlot,
    /// 源或反向移位的模板ID，仅业务结果不编码网络。
    pub item: ItemId,
    pub move_value: u32,
}

impl NativeBagState {
    pub fn slot_identity(&self, slot: u16) -> Option<NativeSlotIdentity> {
        self.stacks
            .iter()
            .find(|row| row.slot == slot)
            .map(|row| NativeSlotIdentity {
                item: row.item,
                quantity: row.quantity,
                instance: self.equipment.get(&slot).copied(),
            })
    }
    fn plan_move(
        &self,
        request: NativeMoveRequest,
        inventory: &Inventory,
    ) -> Result<(Self, NativeMoveOutcome), NativeBagError> {
        let first = request.source.slot;
        let second = request.destination.slot;
        if first == second {
            return Err(NativeBagError::SameSlot);
        }
        if !valid_slot(self.extra_slots, first) || !valid_slot(self.extra_slots, second) {
            return Err(NativeBagError::InvalidSlot);
        }
        if self.locked.contains(&first) || self.locked.contains(&second) {
            return Err(NativeBagError::LockedSlot);
        }
        let source = self.slot_identity(first);
        let destination = self.slot_identity(second);
        if source != request.source.identity || destination != request.destination.identity {
            return Err(NativeBagError::IdentityMismatch);
        }
        // Registration for durable restoration must not implicitly authorize ordinary C19.
        if source
            .into_iter()
            .chain(destination)
            .any(|entry| crate::native_charm::is_native_charm(entry.item))
        {
            return Err(NativeBagError::UnsupportedItem);
        }
        let item = source
            .or(destination)
            .ok_or(NativeBagError::EmptySlots)?
            .item;
        // 原版入口先校验双向类别可放置，哪怕随后是普通叠放。
        let tab_of = |item: ItemId| known_native_item_rule(item).map(|rule| rule.0);
        for (occupant, to) in [(source, second), (destination, first)] {
            if let Some(entry) = occupant {
                if !legal_for_tab(tab_of(entry.item)?, self.extra_slots, to) {
                    return Err(NativeBagError::InvalidSlot);
                }
            }
        }
        let individual = source.is_some_and(|s| s.instance.is_some())
            || destination.is_some_and(|s| s.instance.is_some());
        if individual && request.quantity > 1 {
            return Err(NativeBagError::InvalidQuantity);
        }
        let (after_source, after_destination, move_value) = if request.quantity == 0 || individual {
            // 包括相同模板的两件独立装备、反向空槽交换。
            (
                destination,
                source,
                if destination.is_some() {
                    0
                } else {
                    request.quantity
                },
            )
        } else {
            let source = source.ok_or(NativeBagError::InvalidQuantity)?;
            let quantity = u64::from(request.quantity);
            let remain = source
                .quantity
                .checked_sub(quantity)
                .ok_or(NativeBagError::InvalidQuantity)?;
            if destination.is_some_and(|d| d.item != source.item) {
                return Err(NativeBagError::DifferentItems);
            }
            let total = destination
                .map_or(0, |d| d.quantity)
                .checked_add(quantity)
                .ok_or(NativeBagError::StackLimit)?;
            let (_, cap) = known_native_item_rule(source.item)?;
            if total > cap {
                return Err(NativeBagError::StackLimit);
            }
            let left = (remain > 0).then_some(NativeSlotIdentity {
                quantity: remain,
                ..source
            });
            let right = Some(NativeSlotIdentity {
                quantity: total,
                ..source
            });
            (left, right, request.quantity)
        };
        let mut stacks: Vec<_> = self
            .stacks
            .iter()
            .copied()
            .filter(|s| s.slot != first && s.slot != second)
            .collect();
        let mut instances: Vec<_> = self
            .equipment_instances()
            .filter(|i| i.slot != first && i.slot != second)
            .collect();
        for (slot, after) in [(first, after_source), (second, after_destination)] {
            if let Some(entry) = after {
                stacks.push(NativeStack {
                    slot,
                    item: entry.item,
                    quantity: entry.quantity,
                });
                if let Some(id) = entry.instance {
                    instances.push(EquipmentInstance { slot, id });
                }
            }
        }
        let next = Self::restore(
            self.extra_slots,
            stacks,
            self.locked_slots(),
            instances,
            self.next_instance,
        )?;
        next.verify_inventory(inventory)?;
        Ok((
            next,
            NativeMoveOutcome {
                source: ExpectedNativeSlot {
                    slot: first,
                    identity: after_source,
                },
                destination: ExpectedNativeSlot {
                    slot: second,
                    identity: after_destination,
                },
                item,
                move_value,
            },
        ))
    }
}
impl Character {
    /// 仅已可信初始化的原生角色；聚合数量/钱包/任务/疲劳无需修改。
    pub fn move_native_bag(
        &mut self,
        request: NativeMoveRequest,
    ) -> Result<NativeMoveOutcome, NativeBagError> {
        let native = self
            .native_bag
            .as_ref()
            .ok_or(NativeBagError::MissingState)?;
        let (next, result) = native.plan_move(request, self.inventory())?;
        self.native_bag = Some(next);
        Ok(result)
    }
}
