//! Original C21 raw Terranium purchase and refined exchange (F236/F237/F238).
//! Unrelated goods remain explicitly deferred at the source boundary.
use crate::{
    craft::NativeCraftView,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    terranium_sale::{self, BUY, Context, DAILY_BUY, STONE},
    town_entry::EntryPacket,
};
use dof100_wire::InventoryRow153;
use serde_json::json;
use std::collections::BTreeSet;
const ORE: i64 = 10312876;
const REFINED: i64 = 10158964;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
enum Before {
    Physical(CharacterRecord),
    // A shared-material order changes the projection itself. Reading both
    // sides through the committed pool would hide the debit and credit.
    Projected(serde_json::Value),
}
pub(crate) struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    before: Option<Before>,
    receipt: Option<(i32, i64, i64)>,
    denial: Vec<EntryPacket>,
}
pub(crate) fn plain_shop_denial() -> Outcome {
    Outcome {
        saved: None,
        before: None,
        receipt: None,
        denial: vec![packet(1, 21, vec![0, 4, 0])],
    }
}
pub(crate) fn shop_feedback_denial(text: &str) -> Result<Outcome, StoreError> {
    let mut outcome = plain_shop_denial();
    for short in [false, true] {
        outcome.denial.push(packet(
            0,
            488,
            crate::town_entry::activity_body(text, short)?,
        ));
    }
    Ok(outcome)
}
pub(crate) fn shop_receipt(
    saved: PreparedSessionCommand,
    before: CharacterRecord,
    slot: i32,
    item: i64,
    total: i64,
) -> Outcome {
    Outcome {
        saved: Some(saved),
        before: Some(Before::Physical(before)),
        receipt: Some((slot, item, total)),
        denial: vec![],
    }
}
pub(crate) fn material_receipt(
    saved: PreparedSessionCommand,
    previous: serde_json::Value,
    slot: i32,
    item: i64,
    total: i64,
) -> Outcome {
    Outcome {
        saved: Some(saved),
        before: Some(Before::Projected(previous)),
        receipt: Some((slot, item, total)),
        denial: vec![],
    }
}
fn denied(owner: bool) -> Result<Outcome, StoreError> {
    Ok(Outcome {
        saved: None,
        before: None,
        receipt: None,
        denial: terranium_sale::purchase_denied(owner)?,
    })
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let reject = || denied(context.owner);
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return reject();
    };
    if body.len() != 17 {
        return reject();
    }
    let output = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let (input, units, limit) = match (output, body[16]) {
        (STONE, 1) => (0, i64::from(BUY), DAILY_BUY as u32),
        (STONE, 2) => (ORE, 1, DAILY_BUY as u32),
        (REFINED, 0) => (STONE, 10, (i32::MAX / 10) as u32),
        _ => return reject(),
    };
    let qty = u32::from_le_bytes(body[4..8].try_into().unwrap());
    if qty == 0 || qty > limit {
        return reject();
    }
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    if !terranium_sale::has_window(context, npc, shop).unwrap_or(false) {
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
    // ExchangeTerranium is unlike C22: the original Selected must still be
    // current. Never silently refresh the stale row or hidden pool token.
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
    if bag.iter().any(|i| {
        i.2 <= 0
            || (i.1 == output || i.1 == input)
                && (!terranium_sale::material_slot(&state, i.0)
                    || terranium_sale::locked_for_craft(&state, i.0))
    }) || bag.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != bag.len()
    {
        return reject();
    }
    // Only raw buying consumes the account's daily quota. Original mode 0
    // neither reserves nor resets these counters, even if the raw quota is full.
    if output == STONE
        && !terranium_sale::reserve_buy(&snapshot, &mut state, qty as i32, context.now)
            .unwrap_or(false)
    {
        return reject();
    }
    let mut gold = state["gold"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0) as i64;
    let amount = i64::from(qty);
    if input == 0 {
        let cost = units * amount;
        if gold < cost {
            return reject();
        }
        gold -= cost;
    } else {
        // Original ConsumeQuestItems consumes the last matching stack first.
        // Clear each fully consumed slot before PlaceInBag can reuse it.
        let original = bag.clone();
        let mut remaining = units * amount;
        for index in (0..bag.len()).rev() {
            if remaining == 0 {
                break;
            }
            if bag[index].1 != input {
                continue;
            }
            let used = remaining.min(bag[index].2);
            remaining -= used;
            if used == bag[index].2 {
                bag.remove(index);
            } else {
                bag[index].2 -= used;
            }
        }
        if remaining != 0 {
            return reject();
        }
        for (slot, _, _) in original {
            if bag.iter().any(|i| i.0 == slot) {
                continue;
            }
            let key = slot.to_string();
            for field in [
                "unsealed",
                "durability",
                "equipment_craft",
                "change_ability",
            ] {
                if let Some(raw) = state.get_mut(field).filter(|v| !v.is_null()) {
                    let Some(map) = raw.as_object_mut() else {
                        return reject();
                    };
                    if map.get(&key).is_some_and(|v| !v.is_null()) {
                        map.shift_remove(&key);
                    }
                }
            }
        }
    }
    // PlaceInBag preserves the original effective inventory order and skips
    // an overflowed stack, before searching the unlocked material positions.
    let (slot, total) = if let Some(index) = bag
        .iter()
        .position(|i| i.1 == output && i.2 <= i64::from(i32::MAX) - amount)
    {
        bag[index].2 += amount;
        (bag[index].0, bag[index].2)
    } else {
        let Some(slot) = (121..=176).find(|slot| {
            terranium_sale::material_slot(&state, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        }) else {
            return reject();
        };
        bag.push((slot, output, amount));
        (slot, amount)
    };
    state["gold"] = json!(gold);
    let order = state.clone();
    let Some(next) =
        crate::tutorial_flags::write_received_items(&runtime, state, &bag, context.now, |item| {
            (item == output).then_some(0)
        })?
    else {
        return reject();
    };
    let mut next_state = next.state()?;
    let mut expected = bag.clone();
    expected.sort_by_key(|i| i.0);
    let mut actual = crate::period_inventory::effective_inventory(&next_state, context.now);
    actual.sort_by_key(|i| i.0);
    if actual != expected {
        return reject();
    }
    crate::sale::preserve_order(&order, &mut next_state);
    let mut next = next;
    next.state_json = next_state.to_string();
    let Ok(next) =
        crate::selection_switch::source_selected_physical(&snapshot, &next).and_then(|row| {
            crate::selection_switch::commit_projection(&snapshot, physical, &row, context.now)
        })
    else {
        return reject();
    };
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            saved: Some(saved),
            before: Some(Before::Physical(before)),
            receipt: Some((slot, output, total)),
            denial: vec![],
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            reject()
        }
        Err(e) => Err(e),
    }
}
/// C21 embeds the original bare item core: the outer class1 ACK does not run
/// the common N14 crafting projection. The later notification does.
fn ack(row: &CharacterRecord, slot: i32, item: i64, total: i64) -> Result<EntryPacket, StoreError> {
    let state = row.state()?;
    let gold = state["gold"]
        .as_i64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let cera = state["cera"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0) as u32;
    let mut attrs = [0; 143];
    crate::inventory::apply_seal(&mut attrs, &state, slot);
    let mut body = vec![1];
    body.extend(gold.to_le_bytes());
    body.extend([0; 8]);
    body.extend(cera.to_le_bytes());
    body.extend(
        InventoryRow153 {
            slot: slot as u16,
            template: u32::try_from(item).map_err(|_| invalid())?,
            quantity: u32::try_from(total).map_err(|_| invalid())?,
            attributes: attrs,
        }
        .encode(),
    );
    body.push(0);
    Ok(packet(1, 21, body))
}
pub(crate) fn publish(
    outcome: Outcome,
    now: i64,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let Some(saved) = outcome.saved.as_ref() else {
        for denial in outcome.denial {
            send(denial)?;
        }
        return Ok(());
    };
    let (slot, item, total) = outcome.receipt.ok_or_else(invalid)?;
    send(ack(&saved.character, slot, item, total)?)?;
    let old = match outcome.before.ok_or_else(invalid)? {
        Before::Physical(before) => {
            crate::inventory::runtime_row(&saved.snapshot, &before, now)?.state()?
        }
        Before::Projected(state) => state,
    };
    let next = crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)?.state()?;
    let old_inventory = crate::period_inventory::effective_inventory(&old, now);
    let new_inventory = crate::period_inventory::effective_inventory(&next, now);
    let old_craft = NativeCraftView::read(&old)?;
    let new_craft = NativeCraftView::read(&next)?;
    for slot in old_inventory
        .iter()
        .chain(&new_inventory)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>()
    {
        let previous = old_inventory.iter().find(|i| i.0 == slot);
        let current = new_inventory.iter().find(|i| i.0 == slot);
        if previous == current && !new_craft.changed_from(&old_craft, slot) {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        send(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&next, slot, item, count, maximum)?,
        ))?;
    }
    Ok(())
}
