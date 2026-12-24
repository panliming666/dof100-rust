//! 原版普通商店指定称号的原子出售计划，不解析 C22 或实际客户端。
use crate::{
    AccountId, Character, CharacterId, ExpectedNativeSlot, InventoryError, InventoryRules,
    ItemChange, ItemId, NativeBagError, NativeBagState, NativeTitleInstance, TITLE_ITEM,
    TitleRecordEvidence,
};
use std::collections::{BTreeMap, BTreeSet};

pub const NATIVE_TITLE_SELL_PRICE: u64 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeTitleSaleLine {
    pub position: ExpectedNativeSlot,
    pub count: u32,
}

/// 原版外层必须确认该具体槽/实例不存在装备属性、换装引用及融合限制，
/// 并检查其它原版禁售规则。未迁移记录缺失不等于已证没有记录。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedTitleSaleRecord {
    pub position: ExpectedNativeSlot,
    pub equipment_records: TitleRecordEvidence,
    pub skill_switch_records: TitleRecordEvidence,
    pub fusion_records: TitleRecordEvidence,
    pub sale_restrictions_verified_absent: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedTitleSaleEvidence<'a> {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub worn: Option<NativeTitleInstance>,
    pub records: &'a [TrustedTitleSaleRecord],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeTitleSaleError {
    MissingState,
    EvidenceRequired,
    EvidenceMismatch,
    InvalidLine,
    DuplicateSlot,
    IdentityMismatch,
    LockedSlot,
    GoldOverflow,
    InvalidWear,
    Bag(NativeBagError),
    Inventory(InventoryError),
}

impl From<NativeBagError> for NativeTitleSaleError {
    fn from(error: NativeBagError) -> Self {
        Self::Bag(error)
    }
}

impl From<InventoryError> for NativeTitleSaleError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeTitleSalePlan {
    replacement: Character,
    sold: Vec<ExpectedNativeSlot>,
    gold_before: u64,
    gold_after: u64,
}

impl NativeTitleSalePlan {
    pub fn replacement(&self) -> &Character {
        &self.replacement
    }
    pub fn sold(&self) -> &[ExpectedNativeSlot] {
        &self.sold
    }
    pub fn gold_before(&self) -> u64 {
        self.gold_before
    }
    pub fn gold_after(&self) -> u64 {
        self.gold_after
    }
}

/// 只读真实原生槽并规划完整候选。仅普通装备栏的原版称号400330062，
/// 每槽独立实例且数量1，一批一个非法即拒绝，不推测任何其它物品售值。
pub fn plan_native_title_sale(
    character: &Character,
    revision: u64,
    rules: &InventoryRules,
    lines: &[NativeTitleSaleLine],
    evidence: Option<TrustedTitleSaleEvidence<'_>>,
) -> Result<NativeTitleSalePlan, NativeTitleSaleError> {
    use NativeTitleSaleError as E;
    let evidence = evidence.ok_or(E::EvidenceRequired)?;
    if evidence.owner != character.owner()
        || evidence.character != character.id()
        || evidence.revision != revision
    {
        return Err(E::EvidenceMismatch);
    }
    let bag = character.native_bag().ok_or(E::MissingState)?;
    let wear = character.native_wear().ok_or(E::MissingState)?;
    bag.verify_inventory(character.inventory())?;
    wear.verify_bag(bag).map_err(|_| E::InvalidWear)?;
    if evidence.worn != wear.title() {
        return Err(E::EvidenceMismatch);
    }
    if lines.is_empty() || lines.len() > usize::from(32 + bag.extra_slots()) {
        return Err(E::InvalidLine);
    }
    if evidence.records.len() != lines.len() {
        return Err(E::EvidenceMismatch);
    }
    let title = ItemId::new(u64::from(TITLE_ITEM)).map_err(|_| E::InvalidLine)?;
    if rules.stack_limit(title)? != 1 {
        return Err(E::InvalidLine);
    }
    let mut records = BTreeMap::new();
    for record in evidence.records {
        if records.insert(record.position.slot, record).is_some() {
            return Err(E::EvidenceMismatch);
        }
    }
    let locked: BTreeSet<_> = bag.locked_slots().collect();
    let mut sold_slots = BTreeSet::new();
    let mut sold = Vec::with_capacity(lines.len());
    for line in lines {
        let slot = line.position.slot;
        if line.count != 1 || !(9..=40 + bag.extra_slots()).contains(&slot) {
            return Err(E::InvalidLine);
        }
        if !sold_slots.insert(slot) {
            return Err(E::DuplicateSlot);
        }
        if locked.contains(&slot) {
            return Err(E::LockedSlot);
        }
        let actual = bag.slot_identity(slot).ok_or(E::IdentityMismatch)?;
        if line.position.identity != Some(actual) {
            return Err(E::IdentityMismatch);
        }
        if actual.item != title || actual.quantity != 1 || actual.instance.is_none() {
            return Err(E::InvalidLine);
        }
        let record = records.remove(&slot).ok_or(E::EvidenceMismatch)?;
        if record.position != line.position {
            return Err(E::EvidenceMismatch);
        }
        if record.equipment_records != TitleRecordEvidence::ConfirmedAbsent
            || record.skill_switch_records != TitleRecordEvidence::ConfirmedAbsent
            || record.fusion_records != TitleRecordEvidence::ConfirmedAbsent
            || !record.sale_restrictions_verified_absent
        {
            return Err(E::EvidenceRequired);
        }
        sold.push(line.position);
    }
    if !records.is_empty() {
        return Err(E::EvidenceMismatch);
    }
    let quantity = u64::try_from(sold.len()).map_err(|_| E::GoldOverflow)?;
    let credit = quantity
        .checked_mul(NATIVE_TITLE_SELL_PRICE)
        .ok_or(E::GoldOverflow)?;
    let gold_before = character.gold();
    let gold_after = gold_before
        .checked_add(credit)
        .filter(|&gold| gold <= i32::MAX as u64)
        .ok_or(E::GoldOverflow)?;
    let mut replacement = character.clone();
    replacement.inventory.apply_batch(
        rules,
        &[ItemChange::Deduct {
            item: title,
            quantity,
        }],
    )?;
    let remaining = bag
        .stacks()
        .iter()
        .filter(|row| !sold_slots.contains(&row.slot))
        .copied()
        .collect();
    let instances = bag
        .equipment_instances()
        .filter(|instance| !sold_slots.contains(&instance.slot));
    let new_bag = NativeBagState::restore(
        bag.extra_slots(),
        remaining,
        bag.locked_slots(),
        instances,
        bag.next_instance(),
    )?;
    new_bag.verify_inventory(replacement.inventory())?;
    wear.verify_bag(&new_bag).map_err(|_| E::InvalidWear)?;
    replacement.native_bag = Some(new_bag);
    replacement.gold = gold_after;
    Ok(NativeTitleSalePlan {
        replacement,
        sold,
        gold_before,
        gold_after,
    })
}
