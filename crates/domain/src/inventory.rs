//! 与客户端及 PVF 无关的合成物品数量事务。
//! 槽位占用仅为按可配置单栈上限紧凑堆叠的数量模型，不是原版背包布局。

use std::{collections::BTreeMap, error::Error, fmt, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ItemId(NonZeroU64);

impl ItemId {
    pub fn new(value: u64) -> Result<Self, InventoryError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(InventoryError::ZeroItemId)
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventoryError {
    ZeroItemId,
    ZeroStackLimit(ItemId),
    DuplicateRule(ItemId),
    DuplicateItem(ItemId),
    MissingRule(ItemId),
    EmptyBatch,
    NativeSlotStateRequired,
    ZeroQuantity(ItemId),
    QuantityOverflow(ItemId),
    InsufficientQuantity(ItemId),
    CapacityExceeded { capacity: u32 },
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroItemId => f.write_str("item identifier must be nonzero"),
            Self::ZeroStackLimit(id) => write!(f, "zero stack limit for item {}", id.get()),
            Self::DuplicateRule(id) => write!(f, "duplicate stack rule for item {}", id.get()),
            Self::DuplicateItem(id) => write!(f, "duplicate restored item {}", id.get()),
            Self::MissingRule(id) => write!(f, "missing rule for item {}", id.get()),
            Self::EmptyBatch => f.write_str("item batch must not be empty"),
            Self::NativeSlotStateRequired => f.write_str("native slot mutation adapter required"),
            Self::ZeroQuantity(id) => write!(f, "zero quantity for item {}", id.get()),
            Self::QuantityOverflow(id) => write!(f, "quantity overflow for item {}", id.get()),
            Self::InsufficientQuantity(id) => {
                write!(f, "insufficient quantity for item {}", id.get())
            }
            Self::CapacityExceeded { capacity } => write!(f, "slot capacity {capacity} exceeded"),
        }
    }
}
impl Error for InventoryError {}

/// 容量与单栈上限必须显式配置，禁止将合成测试数值视作真实游戏规则。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventoryRules {
    capacity: u32,
    limits: BTreeMap<ItemId, NonZeroU64>,
}

impl InventoryRules {
    pub fn new(
        capacity: u32,
        limits: impl IntoIterator<Item = (ItemId, u64)>,
    ) -> Result<Self, InventoryError> {
        let mut result = BTreeMap::new();
        for (item, limit) in limits {
            let limit = NonZeroU64::new(limit).ok_or(InventoryError::ZeroStackLimit(item))?;
            if result.insert(item, limit).is_some() {
                return Err(InventoryError::DuplicateRule(item));
            }
        }
        Ok(Self {
            capacity,
            limits: result,
        })
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    pub fn stack_limit(&self, item: ItemId) -> Result<u64, InventoryError> {
        self.limits
            .get(&item)
            .copied()
            .map(NonZeroU64::get)
            .ok_or(InventoryError::MissingRule(item))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemChange {
    Grant { item: ItemId, quantity: u64 },
    Deduct { item: ItemId, quantity: u64 },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Inventory {
    counts: BTreeMap<ItemId, u64>,
}

impl Inventory {
    pub fn from_counts(
        rules: &InventoryRules,
        counts: impl IntoIterator<Item = (ItemId, u64)>,
    ) -> Result<Self, InventoryError> {
        let mut inventory = Self::default();
        for (item, quantity) in counts {
            if quantity == 0 {
                return Err(InventoryError::ZeroQuantity(item));
            }
            if inventory.counts.insert(item, quantity).is_some() {
                return Err(InventoryError::DuplicateItem(item));
            }
        }
        inventory.occupied_slots(rules)?;
        Ok(inventory)
    }

    pub fn quantity(&self, item: ItemId) -> u64 {
        self.counts.get(&item).copied().unwrap_or(0)
    }

    pub fn counts(&self) -> impl Iterator<Item = (ItemId, u64)> + '_ {
        self.counts
            .iter()
            .map(|(&item, &quantity)| (item, quantity))
    }

    /// 仅计算合成规则下紧凑堆叠需要的槽数，不分配实际槽位。
    pub fn occupied_slots(&self, rules: &InventoryRules) -> Result<u32, InventoryError> {
        let capacity = u64::from(rules.capacity());
        let mut used = 0_u64;
        for (item, quantity) in self.counts() {
            let limit = rules.stack_limit(item)?;
            // ceil(quantity / limit)，而不计算可能溢出的 quantity + limit - 1。
            let slots = quantity / limit + u64::from(quantity % limit != 0);
            // 比较剩余容量再相加，避免多个大数量的槽数求和溢出。
            if slots > capacity - used {
                return Err(InventoryError::CapacityExceeded {
                    capacity: rules.capacity(),
                });
            }
            used += slots;
        }
        Ok(used as u32)
    }

    /// 一次批量变更仅在全部检查通过时替换状态。
    ///
    /// 同类物品的重复行合并，全部扣除必须由批次开始前的库存承担，
    /// 不能用同批次新发放的奖励补足原先不足的扣除。
    /// 扣除后按最终紧凑堆叠校验容量，允许释放的容量用于本批次奖励。
    pub fn apply_batch(
        &mut self,
        rules: &InventoryRules,
        changes: &[ItemChange],
    ) -> Result<(), InventoryError> {
        if changes.is_empty() {
            return Err(InventoryError::EmptyBatch);
        }

        let mut grants = BTreeMap::<ItemId, u64>::new();
        let mut deductions = BTreeMap::<ItemId, u64>::new();
        for &change in changes {
            let (item, quantity, totals) = match change {
                ItemChange::Grant { item, quantity } => (item, quantity, &mut grants),
                ItemChange::Deduct { item, quantity } => (item, quantity, &mut deductions),
            };
            if quantity == 0 {
                return Err(InventoryError::ZeroQuantity(item));
            }
            rules.stack_limit(item)?;
            let total = totals.entry(item).or_default();
            *total = total
                .checked_add(quantity)
                .ok_or(InventoryError::QuantityOverflow(item))?;
        }

        let mut next = self.clone();
        for (item, deduction) in deductions {
            let remaining = next
                .quantity(item)
                .checked_sub(deduction)
                .ok_or(InventoryError::InsufficientQuantity(item))?;
            if remaining == 0 {
                next.counts.remove(&item);
            } else {
                next.counts.insert(item, remaining);
            }
        }
        for (item, grant) in grants {
            let quantity = next
                .quantity(item)
                .checked_add(grant)
                .ok_or(InventoryError::QuantityOverflow(item))?;
            next.counts.insert(item, quantity);
        }
        next.occupied_slots(rules)?;
        *self = next;
        Ok(())
    }
}
