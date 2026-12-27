//! Permanent original Revelation Mia town vendor, all 13 pinned offers.
//! Purchases do not open jars, roll gear, alter dungeon receipts or account
//! fixed materials. The weekly jar counter is a character purchase record.
use crate::{
    gathering_ron,
    quests::NativeQuestCatalog,
    store::{NativeMysqlStore, StoreError},
    terranium_purchase::{self, Outcome},
    terranium_sale::{self, Context},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const NPC: u32 = 100000606;
const SHOP: u32 = 100000350;
const JAR: i64 = 10318088;
const SHARD: i64 = 10318087;
const AIOLITE: i64 = 10312876;
const LEDGER: &str = "chantri_mia_purchases";
#[derive(Clone, Copy)]
struct Price {
    currency: i64,
    count: i64,
    limit: i64,
    stones: i64,
    restores: i64,
}
fn price(item: i64) -> Option<Price> {
    let (currency, count, limit, stones, restores) = match item {
        JAR => (SHARD, 615, 1, 100, 0),
        10318089 => (SHARD, 19, 30, 0, 0),
        10318090 => (SHARD, 10, 60, 0, 0),
        10318091 => (SHARD, 20, 40, 0, 0),
        10318092 => (SHARD, 14, 0, 0, 0),
        10318080 | 10318082 | 10318084 | 10318086 => (SHARD, 482, 0, 0, 0),
        10318128 => (10318089, 1, 0, 0, 10318089),
        10318129 => (10318090, 1, 0, 0, 10318090),
        10318130 => (10318091, 1, 0, 0, 10318091),
        10318131 => (10318092, 1, 0, 0, 0),
        _ => return None,
    };
    Some(Price {
        currency,
        count,
        limit,
        stones,
        restores,
    })
}
fn capacity(item: i64) -> i64 {
    if matches!(item, 10318080 | 10318082 | 10318084 | 10318086) {
        1000
    } else {
        i64::from(i32::MAX)
    }
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn week(now: i64) -> Result<i64, StoreError> {
    // DateOnly(1970-01-01).DayNumber == 719162. Source shifts to UTC+8
    // then subtracts six hours, and uses (DayNumber+4)/7, Thursday 06:00.
    let day = now
        .checked_add(7200)
        .ok_or_else(invalid)?
        .div_euclid(86400)
        .checked_add(719162)
        .ok_or_else(invalid)?;
    Ok(day.checked_add(4).ok_or_else(invalid)? / 7)
}
pub(crate) fn request(body: &[u8]) -> bool {
    if body.len() != 17 || body[16] != 0 {
        return false;
    }
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    matches!((shop, npc), (SHOP, NPC) | (SHOP, 0) | (0, NPC))
}
fn position(state: &Value, item: i64, slot: i32) -> bool {
    if matches!(item, SHARD | AIOLITE) {
        return terranium_sale::material_slot(state, slot);
    }
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (65..=96 + stage * 8).contains(&slot) || (3..=8).contains(&slot)
}
fn clear_paid(state: &mut Value, slot: i32) -> bool {
    let key = slot.to_string();
    for field in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        if let Some(raw) = state.get_mut(field).filter(|v| !v.is_null()) {
            let Some(map) = raw.as_object_mut() else {
                return false;
            };
            if map.get(&key).is_some_and(|v| !v.is_null()) {
                map.shift_remove(&key);
            }
        }
    }
    true
}
fn charge(state: &mut Value, bag: &mut Vec<(i32, i64, i64)>, item: i64, mut due: i64) -> bool {
    let mut slots = bag
        .iter()
        .filter(|i| {
            i.1 == item
                && i.2 > 0
                && position(state, item, i.0)
                && !terranium_sale::locked_for_craft(state, i.0)
        })
        .map(|i| i.0)
        .collect::<Vec<_>>();
    slots.sort_unstable();
    for slot in slots {
        if due == 0 {
            break;
        }
        let Some(at) = bag.iter().position(|i| i.0 == slot) else {
            return false;
        };
        let paid = due.min(bag[at].2);
        due -= paid;
        if paid == bag[at].2 {
            bag.remove(at);
            if !clear_paid(state, slot) {
                return false;
            }
        } else {
            bag[at].2 -= paid;
        }
    }
    due == 0
}
fn reserve(state: &mut Value, item: i64, price: Price, count: i64, current_week: i64) -> bool {
    if price.limit == 0 && price.restores == 0 {
        return true;
    }
    if state.get(LEDGER).is_none_or(Value::is_null) {
        state[LEDGER] = json!({});
    }
    let Some(ledger) = state[LEDGER].as_object_mut() else {
        return false;
    };
    let key = if price.restores == 0 {
        item
    } else {
        price.restores
    }
    .to_string();
    let seen = match ledger.get(&key).filter(|v| !v.is_null()) {
        None => 0,
        Some(v) => {
            let Some(seen) = v.as_i64().filter(|n| (0..=i64::from(i32::MAX)).contains(n)) else {
                return false;
            };
            seen
        }
    };
    let next = if item == JAR {
        if count != 1 || seen >= current_week {
            return false;
        }
        current_week
    } else if price.restores != 0 {
        (seen - count).max(0)
    } else {
        if count > price.limit - seen {
            return false;
        }
        seen + count
    };
    ledger.insert(key, json!(next));
    true
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    fixed: Option<i64>,
) -> Result<Outcome, StoreError> {
    let reject = || Ok(terranium_purchase::plain_shop_denial());
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return reject();
    };
    if !request(body)
        || u32::from_le_bytes(body[8..12].try_into().unwrap()) != SHOP
        || u32::from_le_bytes(body[12..16].try_into().unwrap()) != NPC
        || context.runtime.phase != "Town"
        || context.runtime.town != 92
        || context.runtime.area != 0
        || (i64::from(context.runtime.x) - 566).abs() > 180
        || (i64::from(context.runtime.y) - 150).abs() > 130
        || selected.level < 100
    {
        return reject();
    }
    let completed = NativeQuestCatalog::pinned()?.effective_completed(selected)?;
    if !completed.contains(&12353) && !completed.contains(&12363) {
        return reject();
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let Some(price) = price(item) else {
        return reject();
    };
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    if count == 0
        || count > i64::from(i32::MAX) / price.count
        || price.limit != 0 && count > price.limit
        || count > capacity(item)
    {
        return reject();
    }
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return reject();
        }
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return reject();
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)? != fixed {
        return reject();
    }
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    let Ok(before) = crate::selection_switch::source_selected_physical(&snapshot, &runtime) else {
        return reject();
    };
    if &before != physical {
        return reject();
    }
    let mut state = runtime.state()?;
    let mut bag = crate::period_inventory::effective_inventory(&state, context.now);
    if bag.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return reject();
    }
    // Source Charge considers ascending eligible slots for two distinct costs,
    // and the tentative character count commits only with both payments/output.
    if !charge(&mut state, &mut bag, price.currency, count * price.count)
        || price.stones > 0 && !charge(&mut state, &mut bag, AIOLITE, count * price.stones)
        || !reserve(&mut state, item, price, count, week(context.now)?)
    {
        return reject();
    }
    let (slot, total) = if let Some(at) = bag.iter().position(|i| {
        i.1 == item
            && i.2 <= capacity(item) - count
            && position(&state, item, i.0)
            && !terranium_sale::locked_for_craft(&state, i.0)
    }) {
        bag[at].2 += count;
        (bag[at].0, bag[at].2)
    } else {
        let Some(slot) = (65..=120).chain(3..=8).find(|slot| {
            position(&state, item, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        }) else {
            return reject();
        };
        bag.push((slot, item, count));
        (slot, count)
    };
    let order = state.clone();
    let Some(mut row) = crate::tutorial_flags::write_received_items(
        &runtime,
        state,
        &bag,
        context.now,
        |new_item| (new_item == item).then_some(0),
    )?
    else {
        return reject();
    };
    let mut next_state = row.state()?;
    let mut actual = crate::period_inventory::effective_inventory(&next_state, context.now);
    actual.sort_by_key(|i| i.0);
    bag.sort_by_key(|i| i.0);
    if actual != bag {
        return reject();
    }
    crate::sale::preserve_order(&order, &mut next_state);
    row.state_json = next_state.to_string();
    let Ok(row) =
        crate::selection_switch::source_selected_physical(&snapshot, &row).and_then(|row| {
            crate::selection_switch::commit_projection(&snapshot, physical, &row, context.now)
        })
    else {
        return reject();
    };
    match store.save_native_character_no_cera_delta_stage(&snapshot, &row) {
        Ok(saved) => Ok(terranium_purchase::shop_receipt(
            saved, before, slot, item, total,
        )),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            reject()
        }
        Err(e) => Err(e),
    }
}
pub(crate) fn publish(
    outcome: Outcome,
    now: i64,
    send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    gathering_ron::publish(outcome, now, send)
}
