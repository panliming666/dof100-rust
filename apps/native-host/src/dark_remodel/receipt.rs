use super::{GiftPlan, apply_dark_product, template};
use crate::store::{CharacterRecord, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct SourcePet {
    slot: i32,
    item: u32,
    serial: u32,
    name: Option<String>,
    level: u8,
    exp: u32,
    satiety: u8,
    enchant_card: u32,
    enchant_stage: u8,
    #[serde(skip_serializing_if = "zero")]
    exp_hundredths: u8,
}
fn zero(value: &u8) -> bool {
    *value == 0
}
impl Default for SourcePet {
    fn default() -> Self {
        Self {
            slot: 0,
            item: 0,
            serial: 0,
            name: Some(String::new()),
            level: 1,
            exp: 0,
            satiety: 100,
            enchant_card: 0,
            enchant_stage: 0,
            exp_hundredths: 0,
        }
    }
}
fn validated_pets(state: &Value) -> Result<Vec<SourcePet>, StoreError> {
    let pets: Vec<Option<SourcePet>> = state
        .get("pet_inventory")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord))
        .transpose()?
        .unwrap_or_default();
    let pets: Vec<_> = pets
        .into_iter()
        .collect::<Option<_>>()
        .ok_or(StoreError::InvalidRecord)?;
    let creatures = pets
        .iter()
        .filter(|pet| (0..=159).contains(&pet.slot) || matches!(pet.slot, 1000 | 1001))
        .collect::<Vec<_>>();
    if pets.len() > 277
        || pets.iter().any(|pet| {
            pet.serial == 0
                || pet.item == 0
                || !(0..=271).contains(&pet.slot) && !matches!(pet.slot, 1000 | 1001 | 1027..=1029)
        })
        || pets
            .iter()
            .map(|pet| pet.slot)
            .collect::<BTreeSet<_>>()
            .len()
            != pets.len()
        || creatures
            .iter()
            .map(|pet| pet.serial)
            .collect::<BTreeSet<_>>()
            .len()
            != creatures.len()
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(pets)
}
fn canonical_pets(state: &Value) -> Result<Value, StoreError> {
    serde_json::to_value(validated_pets(state)?).map_err(|_| StoreError::InvalidRecord)
}

/// Both summer pets start at level 1 with no experience. Equipped and
/// appearance pets also own serial numbers, artifacts and food do not.
pub(crate) fn summer_pet(state: &Value, item: u32) -> Option<Value> {
    let pets = validated_pets(state).ok()?;
    let slot = (0..=159).find(|s| pets.iter().all(|pet| pet.slot != *s))?;
    let serial = pets
        .iter()
        .filter(|pet| matches!(pet.slot, 0..=159 | 1000 | 1001))
        .map(|pet| pet.serial)
        .max()
        .unwrap_or(0)
        .checked_add(1)?;
    // Preserve instance metadata (including locks) on existing entries.
    let mut stock = state["pet_inventory"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    stock.push(
        serde_json::to_value(SourcePet {
            slot,
            item,
            serial,
            ..SourcePet::default()
        })
        .ok()?,
    );
    Some(Value::Array(stock))
}

/// Original PreviewGift for a plan that leaves avatar/pet stock unchanged and
/// introduces no timed stone. Both ordinary STK and remodel callers prove that
/// restriction before using this shared preview; receipt validation is later.
pub(crate) fn preview_inventory(
    row: &CharacterRecord,
    inventory: &[(i32, i64, i64)],
    now: i64,
) -> Result<Value, StoreError> {
    let before = row.state()?;
    let mut preview = crate::period_inventory::write_effective_inventory(&before, inventory, now)?;
    let mut avatars = crate::avatar_inventory::read_bag(&before);
    avatars.sort_by_key(|avatar| avatar.slot);
    preview["avatar_inventory"] = json!(
        avatars
            .iter()
            .map(|avatar| (
                avatar.slot,
                avatar.item,
                avatar.period,
                avatar.started,
                avatar.count,
                avatar.ability
            ))
            .collect::<Vec<_>>()
    );
    preview["pet_inventory"] = canonical_pets(&before)?;
    Ok(preview)
}

/// Original CommitGift's preview/receipt/remodel candidate, before its CAS.
/// All new inventory copies are the proven single untimed product in this plan.
pub fn received_candidate(
    row: &CharacterRecord,
    plan: &GiftPlan,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(rule) = template(plan.source)? else {
        return Ok(None);
    };
    let preview = preview_inventory(row, &plan.inventory, now)?;
    let Some(received) = crate::tutorial_flags::write_received_untimed(
        row,
        preview,
        &plan.inventory,
        now,
        |item| (item == rule.item).then_some(rule.durability),
    )?
    else {
        return Ok(None);
    };
    let Some(next) = apply_dark_product(row, plan, &received.state()?, now)? else {
        return Ok(None);
    };
    let mut expected = plan.inventory.clone();
    expected.sort_by_key(|item| item.0);
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    actual.sort_by_key(|item| item.0);
    if actual != expected {
        return Ok(None);
    }
    let mut candidate = row.clone();
    candidate.state_json = crate::source_state_json::state(&next)?;
    Ok(Some(candidate))
}
