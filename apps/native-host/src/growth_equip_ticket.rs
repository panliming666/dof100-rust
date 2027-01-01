//! fd72 equipment-slot completion tickets, excluding awakening and story tickets.
use crate::store::{CharacterRecord, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};
mod service;
pub(crate) use service::publish_projection;
pub use service::{Context, Outcome, execute, publish};
pub mod pass;
pub mod post;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct AdventureRule {
    pub item: i64,
    pub min: i32,
    pub max: i32,
    pub days: i32,
    pub cooldown: i32,
    pub effect: i32,
    pub start_quest: u32,
    pub end_quest: u32,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Rule {
    pub item: i64,
    pub level: i32,
    pub stage: i32,
    pub slot_bit: i32,
    pub quests: [u32; 2],
    pub single: bool,
    pub first: i32,
    pub last: i32,
    pub adventure: Option<AdventureRule>,
    pub monthly: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u32,
    source_commit: String,
    rules: Vec<Rule>,
}
pub fn rules() -> Result<&'static [Rule], StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/growth-equip-ticket-catalog.json"
        ))
        .map_err(|_| StoreError::InvalidRecord)?;
        let expected = [
            10158900, 10303917, 10303918, 10303919, 10319001, 10319002, 10319003, 490009878,
            490025823, 490025824, 490025829, 490710143, 490710144, 490710145, 490711256, 490711257,
            490711258,
        ];
        if data.schema != 1
            || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data.rules.len() != expected.len()
            || data.rules.iter().zip(expected).any(|(rule, item)| {
                let shape = match rule.slot_bit {
                    1 => (60, [674, 649]),
                    2 => (65, [675, 650]),
                    16 => (90, [2635, 2636]),
                    _ => return true,
                };
                rule.item != item
                    || rule.stage != 0
                    || (rule.level, rule.quests) != shape
                    || (rule.first, rule.last) != (65, 120)
                    || rule.monthly != (490710143..=490710145).contains(&item)
                    || rule.adventure.as_ref().is_some_and(|product| {
                        product.item != item
                            || product.min != rule.level
                            || product.max != 100
                            || product.days != 7
                            || product.cooldown != 1000
                            || product.effect != 3
                            || [product.start_quest, product.end_quest] != rule.quests
                    })
                    || rule.adventure.is_some() != (10303917..=10303919).contains(&item)
            })
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(data)
    });
    data.as_ref()
        .map(|data| data.rules.as_slice())
        .map_err(Clone::clone)
}
pub fn rule(item: i64) -> Result<Option<&'static Rule>, StoreError> {
    if crate::starter86::enabled() && (498000002..=498000005).contains(&item) {
        static STARTERS: OnceLock<[Rule; 4]> = OnceLock::new();
        let rules = STARTERS.get_or_init(|| {
            let ticket = |item, level, slot_bit, quests| Rule {
                item,
                level,
                stage: 0,
                slot_bit,
                quests,
                single: true,
                first: 65,
                last: 120,
                adventure: None,
                monthly: false,
            };
            // Bulk lists are resolved for the actual job by the planner below.
            [
                ticket(498000002, 86, 0, [0; 2]),
                ticket(498000003, 86, 0, [0; 2]),
                ticket(498000004, 60, 1, [674, 649]),
                ticket(498000005, 65, 2, [675, 650]),
            ]
        });
        return Ok(rules.iter().find(|r| r.item == item));
    }
    Ok(rules()?.iter().find(|rule| rule.item == item))
}
pub fn slot_stat(state: &Value) -> i32 {
    state
        .get("ex_equip_slot_stat")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
}

/// The source treats a missing or non-array position record as legacy usable.
/// A malformed parent or malformed array cell throws outside the ticket catch.
pub fn adventure_usable(
    row: &CharacterRecord,
    slot: i32,
    product: &AdventureRule,
    now: i64,
) -> Result<bool, StoreError> {
    let state = row.state()?;
    if i32::from(row.level) < product.min
        || i32::from(row.level) > product.max
        || crate::terranium_sale::locked_for_craft(&state, slot)
    {
        return Ok(false);
    }
    let Some(records) = state
        .get("adventure_item_expiry")
        .filter(|value| !value.is_null())
    else {
        return Ok(true);
    };
    let records = records.as_object().ok_or(StoreError::InvalidRecord)?;
    let Some(record) = records.get(&slot.to_string()).and_then(Value::as_array) else {
        return Ok(true);
    };
    let item = record
        .first()
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or(StoreError::InvalidRecord)?;
    if i64::from(item) != product.item {
        return Ok(false);
    }
    let end = record
        .get(1)
        .and_then(Value::as_i64)
        .ok_or(StoreError::InvalidRecord)?;
    Ok(end > now)
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub character: CharacterRecord,
    pub remaining: i64,
    pub rule: &'static Rule,
    pub newly_completed: i32,
}
/// Stage 0 slot unlocks, plus stage-I starter completion lists. The caller owns
/// CurrentPlayer/Town, its UTC cooldown and the C44 versus C507 source row.
pub fn plan(
    row: &CharacterRecord,
    slot: i32,
    ticket: i64,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(rule) = rule(ticket)? else {
        return Ok(None);
    };
    let mut state = row.state()?;
    if slot < 3
        || i32::from(row.level) < rule.level
        || crate::terranium_sale::locked_for_craft(&state, slot)
        || !u16::try_from(slot).is_ok_and(|slot| {
            crate::bag_protection::category_position_open(&state, slot, (rule.first, rule.last))
        })
    {
        return Ok(None);
    }
    let mut inventory = crate::period_inventory::effective_inventory(&state, now);
    let Some(index) = inventory
        .iter()
        .position(|&(position, item, count)| position == slot && item == ticket && count > 0)
    else {
        return Ok(None);
    };
    if inventory.iter().filter(|item| item.0 == slot).count() != 1 {
        return Ok(None);
    }
    if let Some(product) = rule.adventure.as_ref()
        && (inventory[index].2 != 1 || !adventure_usable(row, slot, product, now)?)
    {
        return Ok(None);
    }
    let old_completed = crate::quests::ids(&state, "completed_quests")?;
    let flags = slot_stat(&state);
    if (498000002..=498000005).contains(&ticket) && inventory[index].2 != 1 {
        return Ok(None);
    }
    let route = if rule.slot_bit == 0 {
        let ids = crate::starter86::coupon(row, ticket, &old_completed)?;
        if ids.is_empty() {
            return Ok(None);
        }
        ids
    } else {
        // The starter voucher also skips the optional item quest after the slot unlock.
        match ticket {
            498000004 => vec![674, 649, 676],
            498000005 => vec![675, 650, 677],
            _ => rule.quests.to_vec(),
        }
    };
    if rule.slot_bit != 0 && (old_completed.contains(&rule.quests[1]) || flags & rule.slot_bit != 0)
    {
        return Ok(None);
    }
    let remaining = inventory[index].2 - 1;
    if remaining != 0 {
        inventory[index].2 = remaining;
    } else {
        inventory.remove(index);
        for key in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            let Some(map) = state.get_mut(key).filter(|value| !value.is_null()) else {
                continue;
            };
            let Some(map) = map.as_object_mut() else {
                return Ok(None);
            };
            let key = slot.to_string();
            if map.get(&key).is_some_and(|value| !value.is_null()) {
                map.shift_remove(&key);
            }
        }
    }
    let mut seen = BTreeSet::new();
    let completed = old_completed
        .iter()
        .copied()
        .chain(route)
        .filter(|quest| seen.insert(*quest))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let accepted = crate::quests::accepted_ids(&row.state()?)?
        .into_iter()
        .filter(|quest| !completed.contains(quest) && seen.insert(*quest))
        .collect::<Vec<_>>();
    let Some(spent) = crate::starter86::write_spend(&state, &inventory, now)? else {
        return Ok(None);
    };
    state = spent;
    state["accepted_quests"] = json!(accepted);
    state["completed_quests"] = json!(completed);
    if rule.slot_bit != 0 {
        state["ex_equip_slot_stat"] = json!(flags | rule.slot_bit);
    }
    let mut character = row.clone();
    character.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(Plan {
        character,
        remaining,
        rule,
        newly_completed: completed
            .iter()
            .filter(|quest| !old_completed.contains(quest))
            .count() as i32,
    }))
}
