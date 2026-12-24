//! 原版 C25 mode1 罗杰/梅尔文 product20 材料生产的纯资产计划。
//! 只接受已核实的31个配方、43个原版材料模板。不是NPC/角色授权、仓储提交或客户端ACK。
use crate::{
    Character, InventoryError, InventoryRules, ItemChange, ItemId, NativeBagError, NativeBagState,
    NativeStack,
};
use std::{error::Error, fmt};

pub const ROGER_RECIPE_IDS: [u32; 31] = [
    5057, 5058, 5059, 5060, 5061, 5062, 5063, 5064, 5065, 5066, 5067, 5068, 5069, 5070, 5071, 5072,
    5073, 5074, 5075, 5076, 5077, 5078, 5079, 5080, 5081, 5082, 5083, 5084, 5085, 5101, 5102,
];
pub const ROGER_MATERIAL_IDS: [u32; 43] = [
    3019, 3020, 3021, 3022, 3023, 3027, 3028, 3030, 3134, 3135, 3136, 3137, 3138, 3139, 3140, 3141,
    3142, 3143, 3144, 3145, 3146, 3147, 3148, 3149, 3150, 3151, 3152, 3153, 3154, 3155, 3156, 3157,
    3158, 3159, 3160, 3168, 3169, 3172, 3173, 3174, 3228, 3240, 3241,
];
/// 原版无MOD的普通材料单栈上限，C# StackCapacity 对此固定白名单走 int.MaxValue。
pub const ROGER_MATERIAL_STACK_LIMIT: u64 = i32::MAX as u64;
pub fn roger_material_stack_limit(item: u32) -> Option<u64> {
    ROGER_MATERIAL_IDS
        .binary_search(&item)
        .ok()
        .map(|_| ROGER_MATERIAL_STACK_LIMIT)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RogerRecipe {
    pub id: u32,
    pub ingredient: u32,
    pub required: u16,
    pub gold: u32,
    pub output: u32,
}
impl RogerRecipe {
    /// 依据当前原版product20固定数值，前24项六组四价阶。
    /// 没有目录缺失的配方默认值，也不允许客户端提交材料/单价/结果。
    pub fn lookup(id: u32) -> Option<Self> {
        let (ingredient, required, gold, output) = match id {
            5057..=5080 => {
                let index = (id - 5057) as usize;
                let sources = [3030, 3028, 3142, 3027, 3151, 3156];
                let outputs = [3134, 3138, 3143, 3147, 3152, 3157];
                let prices = [50, 200, 1000, 1400];
                (
                    sources[index / 4],
                    1,
                    prices[index % 4],
                    outputs[index / 4] + (index % 4) as u32,
                )
            }
            5081 => (3021, 1, 1000, 3168),
            5082 => (3022, 1, 1000, 3169),
            5083 => (3023, 1, 1000, 3172),
            5084 => (3020, 1, 1000, 3173),
            5085 => (3019, 1, 1000, 3174),
            5101 => (3228, 10, 1500, 3241),
            5102 => (3241, 10, 2500, 3240),
            _ => return None,
        };
        Some(Self {
            id,
            ingredient,
            required,
            gold,
            output,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RogerProductionError {
    UnknownRecipe,
    InvalidQuantity,
    RuleMismatch,
    GoldOutOfBounds,
    InsufficientGold,
    InsufficientUnlockedMaterials,
    MaterialBagFull,
    InvalidState,
    Inventory(InventoryError),
    Bag(NativeBagError),
}
impl fmt::Display for RogerProductionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native material production: {self:?}")
    }
}
impl Error for RogerProductionError {}
impl From<InventoryError> for RogerProductionError {
    fn from(e: InventoryError) -> Self {
        Self::Inventory(e)
    }
}
impl From<NativeBagError> for RogerProductionError {
    fn from(e: NativeBagError) -> Self {
        Self::Bag(e)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RogerProductionDebit {
    pub slot: u16,
    pub item: ItemId,
    pub quantity: u64,
}
/// 完整的未提交角色替换计划。成品授予数量与合并后的实际栈分别记录，不能冒充成功ACK。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RogerProductionPlan {
    pub recipe: RogerRecipe,
    pub quantity: u16,
    pub gold_cost: u32,
    pub debits: Vec<RogerProductionDebit>,
    /// 刚生产的数量（是变化量，不是合并后总量）。
    pub gained: NativeStack,
    pub resulting_stack: NativeStack,
    replacement: Character,
}
impl RogerProductionPlan {
    pub fn replacement(&self) -> &Character {
        &self.replacement
    }
    /// 后续独立可信服务必须重新校验身份、位置、资格和版本CAS；这里没有保存。
    pub fn into_replacement(self) -> Character {
        self.replacement
    }
}

/// 仅资产计划：不改变原角色，不判断实际NPC/地区/job/前置，也不保存。
/// 未来调用者必须在同一可信角色版本上通过原版资格与仓储CAS。
pub fn plan_roger_production(
    character: &Character,
    rules: &InventoryRules,
    recipe_id: u32,
    quantity: u16,
) -> Result<RogerProductionPlan, RogerProductionError> {
    use RogerProductionError as E;
    let recipe = RogerRecipe::lookup(recipe_id).ok_or(E::UnknownRecipe)?;
    if quantity == 0 {
        return Err(E::InvalidQuantity);
    }
    let input = ItemId::new(u64::from(recipe.ingredient))?;
    let output = ItemId::new(u64::from(recipe.output))?;
    let input_cap = roger_material_stack_limit(recipe.ingredient).ok_or(E::RuleMismatch)?;
    let output_cap = roger_material_stack_limit(recipe.output).ok_or(E::RuleMismatch)?;
    if rules.stack_limit(input)? != input_cap || rules.stack_limit(output)? != output_cap {
        return Err(E::RuleMismatch);
    }
    let quantity64 = u64::from(quantity);
    // 原版金币为非负 i32；不能将当前Rust更宽的未兼容金币值截断。
    let gold_cost = u64::from(recipe.gold)
        .checked_mul(quantity64)
        .ok_or(E::GoldOutOfBounds)?;
    if character.gold() > i32::MAX as u64 || gold_cost > i32::MAX as u64 {
        return Err(E::GoldOutOfBounds);
    }
    let next_gold = character
        .gold()
        .checked_sub(gold_cost)
        .ok_or(E::InsufficientGold)?;
    let required = u64::from(recipe.required)
        .checked_mul(quantity64)
        .ok_or(E::InvalidQuantity)?;
    if required == 0 || required > i32::MAX as u64 || quantity64 > output_cap {
        return Err(E::InvalidQuantity);
    }
    let bag = character.native_bag().ok_or(NativeBagError::MissingState)?;
    bag.verify_inventory(character.inventory())?;
    if let Some(wear) = character.native_wear() {
        wear.verify_bag(bag).map_err(|_| E::InvalidState)?;
    }
    let last = 152 + bag.extra_slots();
    let locked = |slot| bag.locked_slots().any(|s| s == slot);
    let mut inputs: Vec<_> = bag
        .stacks()
        .iter()
        .copied()
        .filter(|s| s.item == input && (121..=last).contains(&s.slot) && !locked(s.slot))
        .collect();
    // 原版 PlanLandMaterial 只按合法未锁材料格升序扣除多个实际栈。
    inputs.sort_by_key(|s| s.slot);
    let mut left = required;
    let mut debits = Vec::new();
    for row in inputs {
        let take = left.min(row.quantity);
        debits.push(RogerProductionDebit {
            slot: row.slot,
            item: input,
            quantity: take,
        });
        left -= take;
        if left == 0 {
            break;
        }
    }
    if left != 0 {
        return Err(E::InsufficientUnlockedMaterials);
    }
    // 通知未来可包含最多255条扣除记录；已知材料栏上限远小于该值。
    if debits.len() + usize::from(gold_cost > 0) > usize::from(u8::MAX) {
        return Err(E::InvalidQuantity);
    }
    let mut stacks = bag.stacks().to_vec();
    for debit in &debits {
        let at = stacks
            .iter()
            .position(|s| s.slot == debit.slot && s.item == debit.item)
            .ok_or(E::InvalidState)?;
        let remain = stacks[at]
            .quantity
            .checked_sub(debit.quantity)
            .ok_or(E::InvalidState)?;
        if remain == 0 {
            stacks.remove(at);
        } else {
            stacks[at].quantity = remain;
        }
    }
    // 按原保存顺序首个能容纳整批且未锁的同类栈；不能把产出分散到多栈。
    let resulting_stack = if let Some(at) = stacks.iter().position(|s| {
        s.item == output
            && (121..=last).contains(&s.slot)
            && !locked(s.slot)
            && s.quantity <= output_cap - quantity64
    }) {
        stacks[at].quantity += quantity64;
        stacks[at]
    } else {
        // 消耗后空出的材料格可立即复用；锁仍然占用。
        let slot = (121..=last)
            .find(|s| !locked(*s) && !stacks.iter().any(|row| row.slot == *s))
            .ok_or(E::MaterialBagFull)?;
        let row = NativeStack {
            slot,
            item: output,
            quantity: quantity64,
        };
        stacks.push(row);
        row
    };
    // 原版 WithInventory 的保存顺序为槽升序。
    stacks.sort_by_key(|s| s.slot);
    let native = NativeBagState::restore(
        bag.extra_slots(),
        stacks,
        bag.locked_slots(),
        bag.equipment_instances(),
        bag.next_instance(),
    )?;
    let mut inventory = character.inventory().clone();
    inventory.apply_batch(
        rules,
        &[
            ItemChange::Deduct {
                item: input,
                quantity: required,
            },
            ItemChange::Grant {
                item: output,
                quantity: quantity64,
            },
        ],
    )?;
    native.verify_inventory(&inventory)?;
    if let Some(wear) = character.native_wear() {
        wear.verify_bag(&native).map_err(|_| E::InvalidState)?;
    }
    let mut replacement = character.clone();
    replacement.gold = next_gold;
    replacement.inventory = inventory;
    replacement.native_bag = Some(native);
    Ok(RogerProductionPlan {
        recipe,
        quantity,
        gold_cost: u32::try_from(gold_cost).map_err(|_| E::GoldOutOfBounds)?,
        debits,
        gained: NativeStack {
            quantity: quantity64,
            ..resulting_stack
        },
        resulting_stack,
        replacement,
    })
}
