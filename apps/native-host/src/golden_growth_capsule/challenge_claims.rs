//! Source-earned challenge claims reached by this action's Town refresh.
//! Finished ledger membership is the original grant authority; no progress or
//! completion receipt is synthesized from the capsule or the target level.
use crate::{
    adventure_account::ChallengeLedger,
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    rules: Vec<Rule>,
    items: Vec<Item>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rule {
    id: i32,
    item: i64,
    quantity: i64,
    emotion: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Range {
    start: i32,
    end: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    item: i64,
    category_start: i32,
    category_end: i32,
    bags: Vec<Range>,
    stack_capacity: i64,
    separate_copies: bool,
    rarity: i32,
    durability: u16,
    voucher_days: i32,
    shared_stone: bool,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static CATALOG: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            let data: Catalog = serde_json::from_slice(include_bytes!(
                "../../resources/native-entry/golden-capsule-challenge-rewards-fd72.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.rules.len() != 178
                || data.items.len() != 26
            {
                return Err(invalid());
            }
            if data
                .rules
                .iter()
                .map(|rule| rule.id)
                .collect::<BTreeSet<_>>()
                .len()
                != data.rules.len()
            {
                return Err(invalid());
            }
            for item in &data.items {
                if item.category_start != 65
                    || item.category_end != 120
                    || item.bags.len() != 4
                    || item.separate_copies
                    || item.rarity != -1
                    || item.durability != 0
                    || item.voucher_days != 0
                    || item.shared_stone
                    || item.stack_capacity <= 0
                {
                    return Err(invalid());
                }
                for (stage, range) in item.bags.iter().enumerate() {
                    if range.start != 65 || range.end != 96 + 8 * stage as i32 {
                        return Err(invalid());
                    }
                }
            }
            for rule in &data.rules {
                if rule.item > 0
                    && (rule.quantity != 1 || !data.items.iter().any(|item| item.item == rule.item))
                {
                    return Err(invalid());
                }
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)
}
fn ledger(data: &Value) -> Result<ChallengeLedger, StoreError> {
    let text = match data.get("ChallengeState") {
        None | Some(Value::Null) => "",
        Some(Value::String(text)) => text,
        _ => return Err(invalid()),
    };
    ChallengeLedger::read_native(text)
}
/// Keep the generated source catalog's insertion order, including 383 before
/// 37, rather than sorting the owned claims by their numeric identifiers.
pub fn pending(data: &Value) -> Result<Vec<i32>, StoreError> {
    let ledger = ledger(data)?;
    Ok(catalog()?
        .rules
        .iter()
        .filter(|rule| {
            ledger.finished.contains_key(&rule.id)
                && !ledger.claimed.contains(&rule.id)
                && (rule.item != 0 || rule.emotion != 0)
        })
        .map(|rule| rule.id)
        .collect())
}
fn claimed_data(data: &Value, state: &ChallengeLedger, id: i32) -> Result<Value, StoreError> {
    let old_text = data
        .get("ChallengeState")
        .and_then(Value::as_str)
        .unwrap_or("");
    let original: Value = if old_text.is_empty() {
        json!({})
    } else {
        serde_json::from_str(old_text).map_err(|_| invalid())?
    };
    // ClaimAdventureChallenge serializes the typed ledger, so unknown ledger
    // properties are dropped. Outer AdventureAccount unknown fields survive.
    let mut encoded = serde_json::to_value(state).map_err(|_| invalid())?;
    encoded
        .as_object_mut()
        .ok_or_else(invalid)?
        .retain(|name, _| {
            matches!(
                name.as_str(),
                "Counts"
                    | "Finished"
                    | "Claimed"
                    | "Distinct"
                    | "DailyDay"
                    | "DailyStreak"
                    | "GatheringTeams"
                    | "GatheringWeek"
                    | "GatheringStreak"
            )
        });
    for name in ["Counts", "Finished", "Distinct", "GatheringTeams"] {
        let mut ordered = serde_json::Map::new();
        let values = encoded[name].as_object().ok_or_else(invalid)?;
        if let Some(old) = original[name].as_object() {
            for key in old.keys() {
                let numeric = key.parse::<i32>().map_err(|_| invalid())?;
                let canonical = numeric.to_string();
                if let Some(value) = values.get(&canonical) {
                    ordered.insert(canonical, value.clone());
                }
            }
        }
        for (key, value) in values {
            ordered.entry(key.clone()).or_insert_with(|| value.clone());
        }
        if matches!(name, "Distinct" | "GatheringTeams") {
            for (key, value) in &mut ordered {
                let Some(previous) = original[name]
                    .as_object()
                    .and_then(|map| {
                        map.iter()
                            .filter(|(alias, _)| {
                                alias.parse::<i32>().ok().map(|n| n.to_string()).as_ref()
                                    == Some(key)
                            })
                            .next_back()
                            .map(|(_, value)| value)
                    })
                    .and_then(Value::as_array)
                else {
                    continue;
                };
                let retained = value.as_array().ok_or_else(invalid)?.clone();
                let mut seen = BTreeSet::new();
                let mut sorted = vec![];
                for entry in previous.iter().chain(&retained) {
                    let number = entry
                        .as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .ok_or_else(invalid)?;
                    if retained.contains(entry) && seen.insert(number) {
                        sorted.push(entry.clone());
                    }
                }
                *value = Value::Array(sorted);
            }
        }
        encoded[name] = Value::Object(ordered);
    }
    let mut claims = vec![];
    let mut seen = BTreeSet::new();
    if let Some(old) = original["Claimed"].as_array() {
        for entry in old {
            let value = entry
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)?;
            if state.claimed.contains(&value) && seen.insert(value) {
                claims.push(json!(value));
            }
        }
    }
    for value in &state.claimed {
        if *value != id && seen.insert(*value) {
            claims.push(json!(value));
        }
    }
    if seen.insert(id) {
        claims.push(json!(id));
    }
    encoded["Claimed"] = Value::Array(claims);
    let mut next = data.clone();
    next["ChallengeState"] = json!(crate::source_state_json::state(&encoded)?);
    Ok(next)
}
pub struct Claim {
    pub character: CharacterRecord,
    pub account: Value,
    pub item: Option<(i64, i64)>,
}
pub fn plan(
    data: &Value,
    row: &CharacterRecord,
    id: i32,
    now: i64,
) -> Result<Option<Claim>, StoreError> {
    let Some(rule) = catalog()?
        .rules
        .iter()
        .find(|rule| rule.id == id && (rule.item != 0 || rule.emotion != 0))
    else {
        return Ok(None);
    };
    let mut state = ledger(data)?;
    if !state.finished.contains_key(&id) || !state.claimed.insert(id) {
        return Ok(None);
    }
    let next = claimed_data(data, &state, id)?;
    if rule.emotion != 0 {
        return Ok(Some(Claim {
            character: row.clone(),
            account: next,
            item: None,
        }));
    }
    let model = catalog()?
        .items
        .iter()
        .find(|model| model.item == rule.item)
        .ok_or_else(invalid)?;
    let original = row.state()?;
    let mut inventory = crate::period_inventory::effective_inventory(&original, now);
    let range = &model.bags[(tutorial_flags::expansion(&original) / 8) as usize];
    if rule.quantity > model.stack_capacity {
        return Ok(None);
    }
    let merge = inventory.iter().position(|entry| {
        entry.1 == rule.item
            && entry.2 <= model.stack_capacity - rule.quantity
            && !tutorial_flags::locked(&original, entry.0)
            && ((range.start..=range.end).contains(&entry.0) || (3..=8).contains(&entry.0))
    });
    let slot = if let Some(index) = merge {
        inventory[index].2 += rule.quantity;
        inventory[index].0
    } else {
        let mut used = inventory
            .iter()
            .map(|entry| entry.0)
            .collect::<BTreeSet<_>>();
        if used.len() != inventory.len() {
            return Ok(None);
        }
        for slot in (range.start..=range.end).chain(3..=8) {
            if tutorial_flags::locked(&original, slot) {
                used.insert(slot);
            }
        }
        let Some(slot) = (range.start..=range.end)
            .chain(3..=8)
            .find(|slot| !used.contains(slot))
        else {
            return Ok(None);
        };
        inventory.push((slot, rule.item, rule.quantity));
        slot
    };
    if tutorial_flags::locked(&original, slot) {
        return Ok(None);
    }
    let Some(character) =
        tutorial_flags::write_received_untimed(row, original, &inventory, now, |item| {
            catalog()
                .ok()?
                .items
                .iter()
                .find(|model| model.item == item)
                .map(|model| model.durability)
        })?
    else {
        return Ok(None);
    };
    Ok(Some(Claim {
        character,
        account: next,
        item: Some((rule.item, rule.quantity)),
    }))
}
