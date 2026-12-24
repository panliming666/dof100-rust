//! 仅固定原版赛丽亚称号的独立实例穿戴交换合同。没有真实装备属性或资格推断。
use crate::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, InventoryError,
    InventoryRules, ItemChange, ItemId, NativeBagError, NativeBagState, NativeSlotIdentity,
    NativeStack,
};
use std::{error::Error, fmt, num::NonZeroU64};

pub const TITLE_ITEM: u32 = 400330062;
pub const TITLE_INTERNAL_SLOT: u16 = 17;
pub const TITLE_ACTOR_SLOT: u16 = 13;

/// 固定 C# e8012992 / PVF 提取元数据已核验的唯一模板。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalTitleMetadata {
    pub minimum_level: u8,
    pub rarity: u8,
    pub internal_slot: u16,
    pub maximum_durability: u16,
}
pub fn original_title_metadata(item: ItemId) -> Option<OriginalTitleMetadata> {
    (item.get() == u64::from(TITLE_ITEM)).then_some(OriginalTitleMetadata {
        minimum_level: 1,
        rarity: 2,
        internal_slot: TITLE_INTERNAL_SLOT,
        maximum_durability: 0,
    })
}
/// 缺少记录不等于已证没有记录；真实属性/换装引用目前未建模。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleRecordEvidence {
    Unknown,
    PresentUnsupported,
    ConfirmedAbsent,
}
/// 只能由可信完整来源核实；不从客户端或未迁移的 V4 缺字段产生。
/// 两侧的装备记录和换装引用皆明确不存在，且绑定到同次角色版本及完整位置。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedTitleRecordProjection {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub bag: ExpectedNativeSlot,
    pub worn: Option<NativeTitleInstance>,
    pub equipment_records: TitleRecordEvidence,
    pub skill_switch_records: TitleRecordEvidence,
}
fn first_free_title_bag_slot(bag: &NativeBagState) -> Option<u16> {
    (9..=40 + bag.extra_slots())
        .find(|slot| bag.slot_identity(*slot).is_none() && !bag.locked_slots().any(|s| s == *slot))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeTitleInstance {
    pub item: ItemId,
    /// Rust 角色范围内的持久实例 ID，不是客户端真实实例编号。
    pub instance: NonZeroU64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeWearState {
    title: Option<NativeTitleInstance>,
    locked: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeWearError {
    MissingState,
    AlreadyInitialized,
    UnsupportedItem,
    InvalidInstance,
    MismatchedIdentity,
    InvalidSlot,
    InvalidQuantity,
    BothEmpty,
    LockedSlot,
    NoFreeEquipmentSlot,
    EligibilityRequired,
    RecordScopeRequired,
    RecordScopeMismatch,
    QuantityMismatch,
    Inventory(InventoryError),
    Bag(NativeBagError),
}
impl fmt::Display for NativeWearError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native title wear: {self:?}")
    }
}
impl Error for NativeWearError {}
impl From<InventoryError> for NativeWearError {
    fn from(e: InventoryError) -> Self {
        Self::Inventory(e)
    }
}
impl From<NativeBagError> for NativeWearError {
    fn from(e: NativeBagError) -> Self {
        Self::Bag(e)
    }
}

impl NativeWearState {
    /// 只能由可信初始化流程明确确认此穿戴位置为空；旧缺失状态不能自动使用。
    pub fn empty() -> Self {
        Self {
            title: None,
            locked: false,
        }
    }
    pub fn restore(
        title: Option<NativeTitleInstance>,
        locked: bool,
    ) -> Result<Self, NativeWearError> {
        if title.is_some_and(|t| t.item.get() != u64::from(TITLE_ITEM)) {
            return Err(NativeWearError::UnsupportedItem);
        }
        Ok(Self { title, locked })
    }
    pub fn title(&self) -> Option<NativeTitleInstance> {
        self.title
    }
    pub fn locked(&self) -> bool {
        self.locked
    }
    /// 全角色实例 ID 不得在携带与穿戴区重复，下一编号必须大于所有已持有的ID。
    pub fn verify_bag(&self, bag: &NativeBagState) -> Result<(), NativeWearError> {
        if let Some(title) = self.title {
            if title.instance >= bag.next_instance()
                || bag.equipment_instances().any(|i| i.id == title.instance)
            {
                return Err(NativeWearError::InvalidInstance);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleBagPosition {
    Explicit(ExpectedNativeSlot),
    /// 原版自动脱下选择普通装备栏 9..40+扩展 第一个未锁且为空的槽，不用快捷栏。
    AutoUnequip,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleExchangeRequest {
    pub bag: TitleBagPosition,
    pub actor_slot: u16,
    pub expected_worn: Option<NativeTitleInstance>,
    pub count: u32,
}
/// 独立可信业务层对具体绑定对象的已核验资格。不能由原始客户端请求自行生成。
/// Rust 当前不实现实际 CanPutOn、职业/等级/附魔/绑定条件；此类型本身也不是认证凭证。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedTitleEligibility {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub item: ItemId,
    pub instance: NonZeroU64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleExchangeOutcome {
    pub bag: ExpectedNativeSlot,
    pub actor_slot: u16,
    pub worn: Option<NativeTitleInstance>,
}

impl Character {
    pub fn native_wear(&self) -> Option<&NativeWearState> {
        self.native_wear.as_ref()
    }
    /// 可信完整穿戴快照，一次性初始化。V3旧角色的 None 不是已知空。
    pub fn initialize_native_wear(&mut self, wear: NativeWearState) -> Result<(), NativeWearError> {
        if self.native_wear.is_some() {
            return Err(NativeWearError::AlreadyInitialized);
        }
        let bag = self.native_bag().ok_or(NativeWearError::MissingState)?;
        wear.verify_bag(bag)?;
        self.native_wear = Some(wear);
        Ok(())
    }
    pub fn set_native_title_lock(&mut self, locked: bool) -> Result<bool, NativeWearError> {
        let wear = self
            .native_wear
            .as_mut()
            .ok_or(NativeWearError::MissingState)?;
        let changed = wear.locked != locked;
        wear.locked = locked;
        Ok(changed)
    }
    /// 原版资格的限定实现。实际存档等级、模板与完整预计位置决定资格；
    /// 无任何外部自定义资格批准输入。属性/换装引用未明则拒绝，不将V4缺失视为无记录。
    pub fn exchange_original_title(
        &mut self,
        revision: u64,
        rules: &InventoryRules,
        request: TitleExchangeRequest,
        projection: Option<TrustedTitleRecordProjection>,
    ) -> Result<TitleExchangeOutcome, NativeWearError> {
        let p = projection.ok_or(NativeWearError::RecordScopeRequired)?;
        if p.equipment_records != TitleRecordEvidence::ConfirmedAbsent
            || p.skill_switch_records != TitleRecordEvidence::ConfirmedAbsent
        {
            return Err(NativeWearError::RecordScopeRequired);
        }
        if p.owner != self.owner() || p.character != self.id() || p.revision != revision {
            return Err(NativeWearError::RecordScopeMismatch);
        }
        let bag = self.native_bag().ok_or(NativeWearError::MissingState)?;
        let wear = self.native_wear().ok_or(NativeWearError::MissingState)?;
        bag.verify_inventory(self.inventory())?;
        wear.verify_bag(bag)?;
        if request.actor_slot != TITLE_ACTOR_SLOT {
            return Err(NativeWearError::InvalidSlot);
        }
        if request.count > 1 {
            return Err(NativeWearError::InvalidQuantity);
        }
        let slot = match request.bag {
            TitleBagPosition::Explicit(b) => b.slot,
            TitleBagPosition::AutoUnequip => {
                first_free_title_bag_slot(bag).ok_or(NativeWearError::NoFreeEquipmentSlot)?
            }
        };
        let actual = ExpectedNativeSlot {
            slot,
            identity: bag.slot_identity(slot),
        };
        if p.bag != actual
            || p.worn != wear.title()
            || p.worn != request.expected_worn
            || matches!(request.bag,TitleBagPosition::Explicit(expected) if expected!=actual)
        {
            return Err(NativeWearError::RecordScopeMismatch);
        }
        // 实际入口 WeaponRules.CanWear + CanPutOn 仅称号内部位17/min1：
        // 非武器、非特殊解锁位；rarity2不触发SecondMyth/rarity5护石或4/6穿戴绑定。
        // 其他装备不在此目录，不能用默认参数通过。
        let approval = if let Some(incoming) = actual.identity {
            let meta =
                original_title_metadata(incoming.item).ok_or(NativeWearError::UnsupportedItem)?;
            if meta.internal_slot != TITLE_INTERNAL_SLOT || self.level() < meta.minimum_level {
                return Err(NativeWearError::EligibilityRequired);
            }
            if incoming.quantity != 1 {
                return Err(NativeWearError::InvalidQuantity);
            }
            Some(VerifiedTitleEligibility {
                owner: self.owner(),
                character: self.id(),
                revision,
                item: incoming.item,
                instance: incoming.instance.ok_or(NativeWearError::InvalidInstance)?,
            })
        } else {
            None
        };
        self.exchange_native_title(revision, rules, request, approval)
    }

    /// 仅特定称号的位置交换与守恒，不生成原版穿戴网络包。
    /// 资格由独立可信层送入，并绑定当前角色revision及具体实例。
    pub fn exchange_native_title(
        &mut self,
        revision: u64,
        rules: &InventoryRules,
        request: TitleExchangeRequest,
        approval: Option<VerifiedTitleEligibility>,
    ) -> Result<TitleExchangeOutcome, NativeWearError> {
        if request.actor_slot != TITLE_ACTOR_SLOT {
            return Err(NativeWearError::InvalidSlot);
        }
        if request.count > 1 {
            return Err(NativeWearError::InvalidQuantity);
        }
        let bag = self.native_bag().ok_or(NativeWearError::MissingState)?;
        let wear = self.native_wear().ok_or(NativeWearError::MissingState)?;
        bag.verify_inventory(self.inventory())?;
        wear.verify_bag(bag)?;
        if wear.title != request.expected_worn {
            return Err(NativeWearError::MismatchedIdentity);
        }
        if wear.locked {
            return Err(NativeWearError::LockedSlot);
        }
        let slot = match request.bag {
            TitleBagPosition::Explicit(expected) => {
                if !(3..=40 + bag.extra_slots()).contains(&expected.slot) {
                    return Err(NativeWearError::InvalidSlot);
                }
                if bag.slot_identity(expected.slot) != expected.identity {
                    return Err(NativeWearError::MismatchedIdentity);
                }
                expected.slot
            }
            TitleBagPosition::AutoUnequip => {
                if wear.title.is_none() {
                    return Err(NativeWearError::BothEmpty);
                }
                first_free_title_bag_slot(bag).ok_or(NativeWearError::NoFreeEquipmentSlot)?
            }
        };
        if bag.locked_slots().any(|locked| locked == slot) {
            return Err(NativeWearError::LockedSlot);
        }
        let incoming = match bag.slot_identity(slot) {
            None => None,
            Some(identity) => {
                if identity.item.get() != u64::from(TITLE_ITEM) {
                    return Err(NativeWearError::UnsupportedItem);
                }
                if identity.quantity != 1 {
                    return Err(NativeWearError::InvalidQuantity);
                }
                let instance = identity.instance.ok_or(NativeWearError::InvalidInstance)?;
                let title = NativeTitleInstance {
                    item: identity.item,
                    instance,
                };
                let expected = VerifiedTitleEligibility {
                    owner: self.owner(),
                    character: self.id(),
                    revision,
                    item: title.item,
                    instance,
                };
                if approval != Some(expected) {
                    return Err(NativeWearError::EligibilityRequired);
                }
                Some(title)
            }
        };
        let outgoing = wear.title;
        if incoming.is_none() && outgoing.is_none() {
            return Err(NativeWearError::BothEmpty);
        }
        let item = ItemId::new(u64::from(TITLE_ITEM))?;
        if rules.stack_limit(item)? != 1 {
            return Err(NativeWearError::InvalidQuantity);
        }
        let total_before = self
            .inventory
            .quantity(item)
            .checked_add(u64::from(outgoing.is_some()))
            .ok_or(NativeWearError::QuantityMismatch)?;
        let mut inventory = self.inventory.clone();
        match (incoming, outgoing) {
            (Some(_), None) => {
                inventory.apply_batch(rules, &[ItemChange::Deduct { item, quantity: 1 }])?
            }
            (None, Some(_)) => {
                inventory.apply_batch(rules, &[ItemChange::Grant { item, quantity: 1 }])?
            }
            _ => {}
        }
        let mut stacks: Vec<_> = bag
            .stacks()
            .iter()
            .copied()
            .filter(|s| s.slot != slot)
            .collect();
        let mut instances: Vec<_> = bag
            .equipment_instances()
            .filter(|i| i.slot != slot)
            .collect();
        if let Some(outgoing) = outgoing {
            stacks.push(NativeStack {
                slot,
                item: outgoing.item,
                quantity: 1,
            });
            instances.push(EquipmentInstance {
                slot,
                id: outgoing.instance,
            });
        }
        let next_bag = NativeBagState::restore(
            bag.extra_slots(),
            stacks,
            bag.locked_slots(),
            instances,
            bag.next_instance(),
        )?;
        let next_wear = NativeWearState::restore(incoming, wear.locked)?;
        next_bag.verify_inventory(&inventory)?;
        next_wear.verify_bag(&next_bag)?;
        let total_after = inventory
            .quantity(item)
            .checked_add(u64::from(incoming.is_some()))
            .ok_or(NativeWearError::QuantityMismatch)?;
        if total_before != total_after {
            return Err(NativeWearError::QuantityMismatch);
        }
        let bag = ExpectedNativeSlot {
            slot,
            identity: outgoing.map(|title| NativeSlotIdentity {
                item: title.item,
                quantity: 1,
                instance: Some(title.instance),
            }),
        };
        self.inventory = inventory;
        self.native_bag = Some(next_bag);
        self.native_wear = Some(next_wear);
        Ok(TitleExchangeOutcome {
            bag,
            actor_slot: TITLE_ACTOR_SLOT,
            worn: incoming,
        })
    }
}
