//! Original fd72's five products and seven independently configured remodel boxes.
use crate::{
    craft::CraftState,
    store::{CharacterRecord, StoreError},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

const FIRST: i64 = 490017043;
mod receipt;
pub use receipt::received_candidate;
pub(crate) use receipt::{preview_inventory, summer_pet};
mod service;
pub use service::{Context, Outcome, execute, publish, recognizes};
pub(crate) use service::{commit_received, rejected};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Template {
    pub r#box: i64,
    pub item: i64,
    pub step: i32,
    pub minimum: i32,
    pub maximum: i32,
    pub category: u8,
    pub color: u8,
    pub durability: u16,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    source_sha256: String,
    templates: Vec<Template>,
}
pub fn templates() -> Result<&'static [Template], StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            let data: Catalog = serde_json::from_str(include_str!(
                "../resources/native-entry/dark-remodel-catalog.json"
            ))
            .map_err(|_| StoreError::InvalidRecord)?;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.source_sha256
                    != "81d16b9aef7b7b478e700c2774a880d9973c7d81aff926b9fcf3a351e6d99275"
                || data.templates.len() != 35
                || data.templates.iter().enumerate().any(|(index, row)| {
                    row.r#box != FIRST + index as i64
                        || row.item
                            != [100070753, 100060818, 100312944, 100390412, 400310402][index / 7]
                        || row.step != index as i32 % 7 + 1
                        || row.minimum != 1
                        || row.maximum != 100
                        || row.category != 0
                        || row.color != 0
                        || row.durability != [38, 33, 0, 0, 0][index / 7]
                })
            {
                return Err(StoreError::InvalidRecord);
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    Ok(&data.templates)
}
pub fn template(item: i64) -> Result<Option<&'static Template>, StoreError> {
    if !(FIRST..=FIRST + 34).contains(&item) {
        return Ok(None);
    }
    Ok(templates()?.get((item - FIRST) as usize))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Reward {
    pub item: i64,
    pub count: i64,
    pub kind: String,
    pub model: i32,
    pub ability: i32,
    pub upgrade: i32,
    pub forge: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct GiftPlan {
    pub slot: u16,
    pub source: i64,
    pub open_count: u32,
    pub inventory: Vec<(i32, i64, i64)>,
    pub rewards: Vec<Reward>,
    pub new_avatar_slots: Vec<i32>,
}
/// Pure BuildOne for one of these 35 native selection boxes. No stock is saved.
pub fn plan(row: &CharacterRecord, body: &[u8], now: i64) -> Result<Option<GiftPlan>, StoreError> {
    if body.len() != 14
        || body[12] != 0
        || body[13] != 0
        || u32::from_le_bytes(body[2..6].try_into().unwrap()) != 1
    {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let state = row.state()?;
    let mut inventory = crate::tutorial_flags::inventory(&state, now);
    let found: Vec<_> = inventory
        .iter()
        .enumerate()
        .filter(|(_, item)| item.0 == i32::from(slot))
        .collect();
    if found.len() != 1 {
        return Ok(None);
    }
    let (index, &(_, source, count)) = found[0];
    let Some(rule) = template(source)? else {
        return Ok(None);
    };
    if i32::from(row.level) < rule.minimum
        || i32::from(row.level) > rule.maximum
        || crate::terranium_sale::locked_for_craft(&state, i32::from(slot))
        || body[6] != rule.category
        || body[7] != rule.color
        || i64::from(u32::from_le_bytes(body[8..12].try_into().unwrap())) != rule.item
    {
        return Ok(None);
    }
    if count == 1 {
        inventory.remove(index);
    } else {
        inventory[index].2 -= 1;
    }
    let mut used: BTreeSet<_> = inventory.iter().map(|item| item.0).collect();
    if used.len() != inventory.len() {
        return Ok(None);
    }
    let last = 40 + crate::tutorial_flags::expansion(&state);
    for target in 9..=last {
        if crate::terranium_sale::locked_for_craft(&state, target) {
            used.insert(target);
        }
    }
    let Some(target) = (9..=last).find(|target| !used.contains(target)) else {
        return Ok(None);
    };
    inventory.push((target, rule.item, 1));
    Ok(Some(GiftPlan {
        slot,
        source,
        open_count: 1,
        inventory,
        rewards: vec![Reward {
            item: rule.item,
            count: 1,
            kind: "equipment".into(),
            model: 3,
            ability: 0,
            upgrade: rule.step,
            forge: 0,
        }],
        new_avatar_slots: Vec::new(),
    }))
}
/// Original ApplyDarkProduct: the caller supplies the state after receipt hooks.
/// A newly allocated slot is independent of all old copies and their upgrades.
pub fn apply_dark_product(
    row: &CharacterRecord,
    plan: &GiftPlan,
    received: &Value,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    let Some(rule) = template(plan.source)? else {
        return Ok(None);
    };
    if plan.open_count != 1 || plan.rewards.len() != 1 {
        return Ok(None);
    }
    let reward = &plan.rewards[0];
    if reward.kind != "equipment"
        || reward.count != 1
        || reward.forge != 0
        || reward.item != rule.item
        || reward.upgrade != rule.step
    {
        return Ok(None);
    }
    let used: BTreeSet<_> = crate::tutorial_flags::inventory(&row.state()?, now)
        .iter()
        .map(|item| item.0)
        .collect();
    let target: Vec<_> = plan
        .inventory
        .iter()
        .filter(|item| {
            (9..=64).contains(&item.0)
                && !used.contains(&item.0)
                && item.1 == reward.item
                && item.2 == 1
        })
        .collect();
    if target.len() != 1 {
        return Ok(None);
    }
    let target = target[0].0;
    let mut records = source_crafting(received)?;
    let record = serde_json::to_value(CraftState {
        item: reward.item,
        upgrade: reward.upgrade,
        ..CraftState::default()
    })
    .map_err(|_| StoreError::InvalidRecord)?;
    if let Some((_, previous)) = records.iter_mut().find(|(key, _)| *key == target) {
        *previous = record;
    } else {
        records.push((target, record));
    }
    let mut map = serde_json::Map::new();
    for (key, record) in records {
        map.insert(key.to_string(), record);
    }
    let mut next = received.clone();
    next.as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert("equipment_craft".into(), Value::Object(map));
    let stored = source_crafting(&next)?;
    Ok(stored
        .iter()
        .any(|(key, craft)| {
            *key == target
                && craft.get("Item").and_then(Value::as_i64) == Some(reward.item)
                && craft.get("Upgrade").and_then(Value::as_i64) == Some(i64::from(reward.upgrade))
        })
        .then_some(next))
}

// GetCraftState's serializer accepts explicit null reference strings. Keep
// that local source behavior while retaining the existing typed numeric model.
fn normalize_reference_strings(value: &mut Value) -> Result<(), StoreError> {
    let object = value.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    for key in ["Myth", "Gems"] {
        if object.get(key).is_some_and(Value::is_null) {
            object.insert(key.into(), Value::String(String::new()));
        }
    }
    if let Some(fusion) = object.get_mut("Fusion").filter(|value| !value.is_null()) {
        let fusion = fusion.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        if fusion.get("Options").is_none_or(Value::is_null) {
            fusion.insert("Options".into(), Value::String(String::new()));
        }
        if let Some(source) = fusion.get_mut("Source").filter(|value| !value.is_null()) {
            normalize_reference_strings(source)?;
        }
    }
    Ok(())
}
fn restore_reference_strings(original: &Value, typed: &mut Value) {
    for key in ["Myth", "Gems"] {
        if original.get(key).is_some_and(Value::is_null) {
            typed[key] = Value::Null;
        }
    }
    if let (Some(old), Some(new)) = (
        original.get("Fusion").filter(|value| value.is_object()),
        typed.get_mut("Fusion").filter(|value| value.is_object()),
    ) {
        if old.get("Options").is_none_or(Value::is_null) {
            new["Options"] = Value::Null;
        }
        if let (Some(old), Some(new)) = (
            old.get("Source").filter(|value| value.is_object()),
            new.get_mut("Source").filter(|value| value.is_object()),
        ) {
            restore_reference_strings(old, new);
        }
    }
}
fn source_crafting(state: &Value) -> Result<Vec<(i32, Value)>, StoreError> {
    let Some(raw) = state
        .get("equipment_craft")
        .filter(|value| !value.is_null())
    else {
        return Ok(Vec::new());
    };
    let mut records: Vec<(i32, Value)> = Vec::new();
    for (key, value) in raw.as_object().ok_or(StoreError::InvalidRecord)? {
        // Same .NET integer-key grammar as the pinned Relic 27-case source test.
        let key = key.parse::<i32>().map_err(|_| StoreError::InvalidRecord)?;
        let stored = if value.is_null() {
            Value::Null
        } else {
            let mut normalized = value.clone();
            normalize_reference_strings(&mut normalized)?;
            let craft: CraftState =
                serde_json::from_value(normalized).map_err(|_| StoreError::InvalidRecord)?;
            let mut typed = serde_json::to_value(craft).map_err(|_| StoreError::InvalidRecord)?;
            restore_reference_strings(value, &mut typed);
            typed
        };
        if let Some((_, previous)) = records.iter_mut().find(|(position, _)| *position == key) {
            *previous = stored;
        } else {
            records.push((key, stored));
        }
    }
    Ok(records)
}
pub fn apply_dark_product_json(
    row: &CharacterRecord,
    plan: &GiftPlan,
    received: &str,
    now: i64,
) -> Result<Option<String>, StoreError> {
    let received = serde_json::from_str(received).map_err(|_| StoreError::InvalidRecord)?;
    apply_dark_product(row, plan, &received, now)?
        .map(|next| crate::source_state_json::state(&next))
        .transpose()
}
pub fn opened(plan: &GiftPlan) -> Vec<u8> {
    let mut body = vec![1, 0];
    body.extend_from_slice(&(plan.source as u32).to_le_bytes());
    body.extend_from_slice(&plan.slot.to_le_bytes());
    body.extend_from_slice(&plan.open_count.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&(plan.rewards.len() as u16).to_le_bytes());
    for reward in &plan.rewards {
        body.extend_from_slice(&(reward.item as u32).to_le_bytes());
        body.extend_from_slice(&(reward.count as u32).to_le_bytes());
        body.extend_from_slice(&[0, 1]);
    }
    body
}
