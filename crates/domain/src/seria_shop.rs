//! C# 9ad89da 普通赛丽亚商店限定价格及原版槽规划。
//! 仅可信同版本原生槽视图可规划；槽位本身尚不在 Rust 仓储持久化。
use crate::{
    AccountId, Character, CharacterId, InventoryError, InventoryRules, ItemChange, ItemId,
    NativeBagError, Product, ProductCatalog, ProductId, PurchaseError, PurchaseLine,
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const SERIA_NPC: u32 = 2;
pub const SERIA_SHOP: u32 = 15;
pub const SERIA_TOWN: u32 = 38;
pub const SERIA_AREA: u32 = 1;
pub const COLORLESS_ITEM: u32 = 3037;
pub const COLORLESS_SLOT: u16 = 367;
const NATIVE_STACK_MAX: u64 = i32::MAX as u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeriaPrice {
    Gold(u64),
    Colorless(u64),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeriaTab {
    FixedCube(u16),
    Consumable,
    Material,
    Equipment,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SeriaOffer {
    pub item: u32,
    pub price: SeriaPrice,
    pub stack_limit: u64,
    pub tab: SeriaTab,
    /// C# 账号货仓规则的元数据，不实现实际绑定或账号货仓。
    pub account_cargo_allowed: bool,
}
impl SeriaOffer {
    pub const ITEMS: [u32; 15] = [
        3033, 3034, 3035, 3036, 1106, 1107, 1108, 1112, 1113, 1114, 2680313, 2680314, 2680328,
        2680329, 400330062,
    ];
    pub fn lookup(item: u32) -> Result<Self, SeriaShopError> {
        let (price, stack_limit, tab, account_cargo_allowed) = match item {
            3033..=3036 => (
                SeriaPrice::Colorless(5),
                NATIVE_STACK_MAX,
                SeriaTab::FixedCube((item - 3033) as u16 + 363),
                true,
            ),
            1106 | 1112 => (
                SeriaPrice::Gold(100),
                NATIVE_STACK_MAX,
                SeriaTab::Consumable,
                true,
            ),
            1107 | 1113 => (
                SeriaPrice::Gold(200),
                NATIVE_STACK_MAX,
                SeriaTab::Consumable,
                true,
            ),
            1108 | 1114 => (
                SeriaPrice::Gold(400),
                NATIVE_STACK_MAX,
                SeriaTab::Consumable,
                true,
            ),
            2680313 | 2680314 | 2680328 | 2680329 => {
                (SeriaPrice::Gold(100), 1000, SeriaTab::Material, true)
            }
            400330062 => (SeriaPrice::Gold(1), 1, SeriaTab::Equipment, false),
            490711078..=490711080 => return Err(SeriaShopError::SeparateActivity),
            _ => return Err(SeriaShopError::UnknownItem),
        };
        Ok(Self {
            item,
            price,
            stack_limit,
            tab,
            account_cargo_allowed,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SeriaRoom {
    pub npc: u32,
    pub shop: u32,
    pub town: u32,
    pub area: u32,
    pub special_run: u32,
    pub special_party: u32,
    pub raid_channel: bool,
}
impl SeriaRoom {
    pub fn ordinary(self) -> bool {
        (self.npc, self.shop, self.town, self.area)
            == (SERIA_NPC, SERIA_SHOP, SERIA_TOWN, SERIA_AREA)
            && self.special_run == 0
            && self.special_party == 0
            && !self.raid_channel
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStack {
    pub slot: u16,
    pub item: ItemId,
    pub quantity: u64,
}
/// 未持久化的原生背包投影，仅由可信调用方提供完整已验证的同版本快照。
/// 不含钱包、穿戴装备或独立容器；所有携带物品数量必须与聚合背包一致。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeBagView {
    owner: AccountId,
    character: CharacterId,
    revision: u64,
    extra_slots: u16,
    stacks: Vec<NativeStack>,
    locked: BTreeSet<u16>,
}
impl NativeBagView {
    pub fn new(
        owner: AccountId,
        character: CharacterId,
        revision: u64,
        extra_slots: u16,
        stacks: Vec<NativeStack>,
        locked: impl IntoIterator<Item = u16>,
    ) -> Result<Self, SeriaShopError> {
        if !matches!(extra_slots, 0 | 8 | 16 | 24) {
            return Err(SeriaShopError::InvalidBagView);
        }
        let mut slots = BTreeSet::new();
        for stack in &stacks {
            if stack.slot == 0 || stack.quantity == 0 || !slots.insert(stack.slot) {
                return Err(SeriaShopError::InvalidBagView);
            }
        }
        let mut locks = BTreeSet::new();
        for slot in locked {
            if slot == 0 || !locks.insert(slot) {
                return Err(SeriaShopError::InvalidBagView);
            }
        }
        Ok(Self {
            owner,
            character,
            revision,
            extra_slots,
            stacks,
            locked: locks,
        })
    }
    pub fn owner(&self) -> AccountId {
        self.owner
    }
    pub fn character(&self) -> CharacterId {
        self.character
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Single-slot immutable observation for the stage-set preview only.
    pub(crate) fn observed_stage_slot(&self, slot: u16) -> Option<(&NativeStack, bool, bool)> {
        self.stacks.iter().find(|row| row.slot == slot).map(|row| {
            (
                row,
                self.locked.contains(&slot),
                (9..=40 + self.extra_slots).contains(&slot),
            )
        })
    }
    fn verify(&self, character: &Character) -> Result<(), SeriaShopError> {
        if self.owner != character.owner() || self.character != character.id() {
            return Err(SeriaShopError::InvalidBagView);
        }
        let mut map = BTreeMap::<ItemId, u64>::new();
        for stack in &self.stacks {
            let quantity = map.entry(stack.item).or_default();
            *quantity = quantity
                .checked_add(stack.quantity)
                .ok_or(SeriaShopError::InvalidBagView)?;
        }
        if map != character.inventory().counts().collect() {
            return Err(SeriaShopError::InvalidBagView);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeriaSlotPlan {
    pub offer: SeriaOffer,
    pub gained: NativeStack,
    pub purchased: u32,
    pub gold_spent: u64,
    pub colorless_spent: u64,
    /// 已初始化原生槽角色同事务持久化；未初始化角色仅保留旧数量规划参考。
    pub projected_stacks: Vec<NativeStack>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeriaShopError {
    UnknownItem,
    SeparateActivity,
    WrongRoom,
    InvalidQuantity,
    InvalidBagView,
    RulesMismatch,
    LockedSlot,
    InsufficientMaterial,
    NativeCapacity,
    ContentStageDenied(ContentAdmission),
    Inventory(InventoryError),
    Purchase(PurchaseError),
    Native(NativeBagError),
}
impl fmt::Display for SeriaShopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Seria ordinary shop: {self:?}")
    }
}
impl Error for SeriaShopError {}
impl From<InventoryError> for SeriaShopError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error)
    }
}
impl From<PurchaseError> for SeriaShopError {
    fn from(error: PurchaseError) -> Self {
        Self::Purchase(error)
    }
}

impl Character {
    /// 可信槽投影校验和规划后，复用既有聚合库存与金币原子操作。
    /// 不将返回的原生槽投影视为实际持久化或客户端回执。
    pub fn buy_seria_quantity(
        &mut self,
        rules: &InventoryRules,
        room: SeriaRoom,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaSlotPlan, SeriaShopError> {
        // Legacy compatibility: this entry is the original CN100 policy only.
        self.buy_seria_quantity_with_stage(
            rules,
            room,
            view,
            item,
            quantity,
            ProgressionPolicy::default(),
            &StageManifest::default(),
        )
    }

    /// Explicit stage-aware purchase. The caller owns a trusted server policy
    /// and immutable configured manifest; never derive either from a request.
    /// All original checks and the atomic role candidate remain shared.
    #[allow(clippy::too_many_arguments)]
    pub fn buy_seria_quantity_with_stage(
        &mut self,
        rules: &InventoryRules,
        room: SeriaRoom,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<SeriaSlotPlan, SeriaShopError> {
        if !room.ordinary() {
            return Err(SeriaShopError::WrongRoom);
        }
        let offer = SeriaOffer::lookup(item)?;
        let admission = manifest.admit(
            policy,
            StageContentKey::ShopOffer {
                shop: room.shop,
                item,
            },
            true, // actual ordinary room and original offer were just verified
        );
        if admission.admission != ContentAdmission::Allowed {
            return Err(SeriaShopError::ContentStageDenied(admission.admission));
        }
        let count = u64::from(quantity);
        if quantity == 0 || quantity > u32::from(u16::MAX) || count > offer.stack_limit {
            return Err(SeriaShopError::InvalidQuantity);
        }
        view.verify(self)?;
        if let Some(native) = self.native_bag() {
            native.verify_view(self, view)?;
        }
        let target = ItemId::new(u64::from(item))?;
        if rules.stack_limit(target)? != offer.stack_limit {
            return Err(SeriaShopError::RulesMismatch);
        }
        let mut projected = view.stacks.clone();
        let mut colorless_spent = 0;
        let mut gold_spent = 0;
        if let SeriaPrice::Colorless(unit) = offer.price {
            let colorless = ItemId::new(u64::from(COLORLESS_ITEM))?;
            if rules.stack_limit(colorless)? != NATIVE_STACK_MAX {
                return Err(SeriaShopError::RulesMismatch);
            }
            colorless_spent = unit * count; // count <= u16::MAX, unit verified constant 5.
            if view.locked.contains(&COLORLESS_SLOT) {
                return Err(SeriaShopError::LockedSlot);
            }
            let index = projected
                .iter()
                .position(|s| s.slot == COLORLESS_SLOT && s.item == colorless)
                .ok_or(SeriaShopError::InsufficientMaterial)?;
            let left = projected[index]
                .quantity
                .checked_sub(colorless_spent)
                .ok_or(SeriaShopError::InsufficientMaterial)?;
            if left == 0 {
                projected.remove(index);
            } else {
                projected[index].quantity = left;
            }
        }
        let gained = place_item(view, &mut projected, offer, target, count)?;
        // 仅在本地副本暂解耦聚合资产，成功后重新附上严格校验的完整槽。
        let mut staged = self.clone();
        let native = staged.native_bag.take();
        match offer.price {
            SeriaPrice::Colorless(_) => {
                let colorless = ItemId::new(u64::from(COLORLESS_ITEM))?;
                staged.apply_inventory_batch(
                    rules,
                    &[
                        ItemChange::Deduct {
                            item: colorless,
                            quantity: colorless_spent,
                        },
                        ItemChange::Grant {
                            item: target,
                            quantity: count,
                        },
                    ],
                )?;
            }
            SeriaPrice::Gold(unit) => {
                let product = ProductId::new(u64::from(item))?;
                let catalog = ProductCatalog::new([Product {
                    id: product,
                    item: target,
                    gold_per_unit: unit,
                    items_per_unit: 1,
                }])?;
                gold_spent = staged.purchase(
                    &catalog,
                    rules,
                    &[PurchaseLine {
                        product,
                        units: count,
                    }],
                )?;
            }
        }
        let plan = SeriaSlotPlan {
            offer,
            gained,
            purchased: quantity,
            gold_spent,
            colorless_spent,
            projected_stacks: projected,
        };
        if let Some(native) = native {
            staged.native_bag = Some(native.apply_seria_plan(&plan, staged.inventory())?);
        }
        *self = staged;
        Ok(plan)
    }
}

fn place_item(
    view: &NativeBagView,
    projected: &mut Vec<NativeStack>,
    offer: SeriaOffer,
    item: ItemId,
    count: u64,
) -> Result<NativeStack, SeriaShopError> {
    let (begin, end, quick) = match offer.tab {
        SeriaTab::FixedCube(slot) => (slot, slot, false),
        SeriaTab::Consumable => (65, 96 + view.extra_slots, true),
        SeriaTab::Material => (121, 152 + view.extra_slots, false),
        SeriaTab::Equipment => (9, 40 + view.extra_slots, false),
    };
    if matches!(offer.tab,SeriaTab::FixedCube(slot) if view.locked.contains(&slot)) {
        return Err(SeriaShopError::LockedSlot);
    }
    let legal = |slot: u16| (begin..=end).contains(&slot) || (quick && (3..=8).contains(&slot));
    // 保留原栈顺序，优先整批合入首个合法、未锁且有容量的同类栈。
    // 不将一次购买拆至多个部分栈；称号独立装备位置。
    let existing = if offer.tab == SeriaTab::Equipment {
        None
    } else {
        projected.iter_mut().find(|s| {
            s.item == item
                && legal(s.slot)
                && !view.locked.contains(&s.slot)
                && s.quantity <= offer.stack_limit - count
        })
    };
    if let Some(stack) = existing {
        stack.quantity += count;
        return Ok(*stack);
    }
    let free =
        |slot: &u16| !view.locked.contains(slot) && !projected.iter().any(|s| s.slot == *slot);
    let slot = (begin..=end)
        .find(free)
        .or_else(|| quick.then(|| (3..=8).find(free)).flatten())
        .ok_or(SeriaShopError::NativeCapacity)?;
    let stack = NativeStack {
        slot,
        item,
        quantity: count,
    };
    projected.push(stack);
    Ok(stack)
}

impl From<NativeBagError> for SeriaShopError {
    fn from(error: NativeBagError) -> Self {
        Self::Native(error)
    }
}
