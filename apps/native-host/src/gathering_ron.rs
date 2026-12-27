//! Original Gathering Ron box/return shelves only (R003 ordinary subroute).
//! The two SKUs, location, cost and character counter are pinned C# facts.
//! No generic goods, event windows, or gift-opening rewards are enabled.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::NativeQuestCatalog,
    store::{NativeMysqlStore, StoreError},
    terranium_purchase::{self, Outcome},
    terranium_sale::{self, Context},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const NPC: u32 = 100000077;
const SHOP: u32 = 100000032;
const BOX: i64 = 490012794;
const RETURN: i64 = 490012797;
const CURRENCY: i64 = 10309367;
const COUNTER: &str = "gathering_ron_490012794";
const LIMIT: i64 = 40;
const PRICE: i64 = 24;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// Match the original positive NPC/shop pair and the two proven zero-ID
/// mismatches. A different potentially valid shop must retain its own route.
pub(crate) fn request(body: &[u8]) -> bool {
    if body.len() != 17 || body[16] != 0 {
        return false;
    }
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    matches!((shop, npc), (SHOP, NPC) | (SHOP, 0) | (0, NPC))
}

fn position(state: &Value, item: i64, slot: i32) -> bool {
    if item == CURRENCY {
        return terranium_sale::material_slot(state, slot);
    }
    if !matches!(item, BOX | RETURN) {
        return false;
    }
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (3..=8).contains(&slot) || (65..=96 + stage * 8).contains(&slot)
}

fn clear_paid_slot(state: &mut Value, slot: i32) -> bool {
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

pub(crate) fn execute(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let reject = || Ok(terranium_purchase::plain_shop_denial());
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return reject();
    };
    if !request(body)
        || u32::from_le_bytes(body[8..12].try_into().unwrap()) != SHOP
        || u32::from_le_bytes(body[12..16].try_into().unwrap()) != NPC
        || selected.level < 94
        || context.runtime.phase != "Town"
        || context.runtime.town != 62
        || context.runtime.area != 0
        || (i64::from(context.runtime.x) - 418).abs() > 180
        || (i64::from(context.runtime.y) - 97).abs() > 130
    {
        return reject();
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    if !matches!(item, BOX | RETURN) || count == 0 || count > i64::from(u16::MAX) {
        return reject();
    }
    let refund = item == RETURN;
    let material = if refund { BOX } else { CURRENCY };
    let mut due = if refund { count } else { count * PRICE };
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
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != selected_fixed_revision
    {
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
    // Source plans the ascending eligible material slots. Locked/wrong-tab
    // copies are skipped, never charged, and full consumption clears metadata.
    let mut paid_slots = bag
        .iter()
        .filter(|i| {
            i.1 == material
                && i.2 > 0
                && position(&state, material, i.0)
                && !terranium_sale::locked_for_craft(&state, i.0)
        })
        .map(|i| i.0)
        .collect::<Vec<_>>();
    paid_slots.sort_unstable();
    for slot in paid_slots {
        if due == 0 {
            break;
        }
        let at = bag.iter().position(|i| i.0 == slot).ok_or_else(invalid)?;
        let paid = due.min(bag[at].2);
        due -= paid;
        if paid == bag[at].2 {
            bag.remove(at);
            if !clear_paid_slot(&mut state, slot) {
                return reject();
            }
        } else {
            bag[at].2 -= paid;
        }
    }
    if due != 0 {
        return reject();
    }
    let used = match state.get(COUNTER).filter(|v| !v.is_null()) {
        None => 0,
        Some(value) => {
            let Some(used) = value.as_i64().filter(|n| (0..=LIMIT).contains(n)) else {
                return reject();
            };
            used
        }
    };
    if !refund && count > LIMIT - used {
        return reject();
    }
    state[COUNTER] = json!(if refund {
        (used - count).max(0)
    } else {
        used + count
    });
    // Source PlaceInBag: first eligible existing stack, then ordinary unlocked
    // consumable tab, then the original six quick positions.
    let (slot, total) = if let Some(at) = bag.iter().position(|i| {
        i.1 == item
            && i.2 <= i64::from(i32::MAX) - count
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
        |new_item| matches!(new_item, BOX | RETURN).then_some(0),
    )?
    else {
        return reject();
    };
    let mut next_state = row.state()?;
    let mut expected = bag;
    expected.sort_by_key(|i| i.0);
    let mut actual = crate::period_inventory::effective_inventory(&next_state, context.now);
    actual.sort_by_key(|i| i.0);
    if actual != expected {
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
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let extra = outcome
        .saved
        .as_ref()
        .map(|saved| (saved.snapshot.clone(), saved.character.clone()));
    terranium_purchase::publish(outcome, now, &mut send)?;
    let Some((snapshot, saved)) = extra else {
        return Ok(());
    };
    // Ordinary source HandleDaphneBuy always publishes the current Gold wallet
    // after the bare C21 ACK and exact sorted craft deltas, even with no cost.
    let runtime = crate::inventory::runtime_row(&snapshot, &saved, now)?;
    let state = runtime.state()?;
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    send(EntryPacket {
        class: 0,
        opcode: 14,
        body: dof100_wire::GoldWallet14::new(gold as u32)
            .map_err(|_| invalid())?
            .encode()
            .to_vec(),
        compressed: false,
    })?;
    let accepted = crate::quests::accepted_ids(&state)?;
    if !accepted.is_empty() {
        let progress = NativeQuestProgressCatalog::pinned()?;
        if accepted
            .iter()
            .any(|id| progress.is_npc_or_collection_objective(*id))
        {
            let view = NativeQuestProgressView::new(
                &runtime,
                NativeQuestCatalog::pinned()?,
                progress,
                now,
            )?;
            send(EntryPacket {
                class: 0,
                opcode: 561,
                body: view.active561()?,
                compressed: false,
            })?;
        }
    }
    Ok(())
}
