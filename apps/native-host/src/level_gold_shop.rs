//! Original 50 pinned NPC/shop ordinary gold listings only (R003 subset).
//! Generated gear, MOD items, Roger production and unsupported parent areas remain closed.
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
const DEFAULT_LIMIT: i64 = 65_535;
fn limit(item: i64) -> i64 {
    if matches!(
        item,
        1170 | 1182
            | 1158
            | 1164
            | 1194
            | 1179
            | 1155
            | 1161
            | 1152
            | 1167
            | 1173
            | 1176
            | 10305900
    ) {
        1000
    } else {
        DEFAULT_LIMIT
    }
}
fn capacity(item: i64) -> i64 {
    if item == 10305900 {
        1000
    } else {
        i64::from(i32::MAX)
    }
}
fn material(item: i64) -> bool {
    matches!(item, 10000224 | 10160931)
}
fn price(npc: u32, shop: u32, item: i64) -> Option<i64> {
    match (npc, shop, item) {
        (1, 2, 3175) | (29, 49, 3175) => Some(10),
        (1, 2, 3161) | (29, 49, 3161) => Some(500),
        (4, 3, 3162) | (29, 49, 3162) => Some(5000),
        (4, 3, 3163) | (29, 49, 3163) => Some(50_000),
        (11, 4, 3164) | (29, 49, 3164) => Some(100_000),
        (5, 5, 6003) | (154, 72, 6003) => Some(10),
        (5, 5, 6002) | (154, 72, 6002) => Some(100),
        (5, 5, 6001) | (154, 72, 6001) => Some(360),
        (5, 5, 6004) | (154, 72, 6004) => Some(60),
        (5, 5, 6009) | (154, 72, 6009) => Some(200),
        (5, 5, 6005) | (154, 72, 6005) => Some(300),
        (5, 5, 6012) | (154, 72, 6012) => Some(510),
        (5, 5, 6006) | (154, 72, 6006) => Some(80),
        (5, 5, 6007) | (154, 72, 6007) => Some(240),
        (5, 5, 6008) | (154, 72, 6008) => Some(570),
        (5, 5, 6010) | (154, 72, 6010) => Some(340),
        (5, 5, 6013) | (154, 72, 6013) => Some(720),
        (
            154,
            72,
            1170 | 1182 | 1158 | 1164 | 1194 | 1179 | 1155 | 1161 | 1152 | 1167 | 1173 | 1176,
        ) => Some(3000),
        (124, 55, 10000224) | (72, 50, 10161084) => Some(1_000_000),
        (72, 50, 10160931) => Some(100_000),
        (610, 265, 10305900) => Some(20_000),
        _ => None,
    }
}
// Source Roger area 3 also sends a dynamic Sirocco challenge N589 on C36.
// Keep that parent route deferred until its original state model is implemented.
fn location(npc: u32, town: u32, area: u32) -> bool {
    matches!(
        (npc, town, area),
        (1, 38, 0)
            | (4, 39, 3)
            | (11, 40, 1 | 4)
            | (29, 40, 0)
            | (5, 39, 4)
            | (154, 17 | 70, 1)
            | (124, 11, 1)
            | (72, 38, 5)
            | (610, 54, 0 | 1)
    )
}
fn parse(body: &[u8]) -> Option<(u32, u32, i64, i64)> {
    if body.len() != 17 || body[16] != 0 {
        return None;
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    Some((npc, shop, item, count))
}
pub(crate) fn request(body: &[u8]) -> bool {
    parse(body).is_some_and(|(npc, shop, item, _)| price(npc, shop, item).is_some())
}
fn position(state: &Value, item: i64, slot: i32) -> bool {
    if material(item) {
        return terranium_sale::material_slot(state, slot);
    }
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (65..=96 + stage * 8).contains(&slot) || (3..=8).contains(&slot)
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
    let Some((npc, shop, item, count)) = parse(body) else {
        return reject();
    };
    let Some(price) = price(npc, shop, item) else {
        return reject();
    };
    if context.runtime.phase != "Town"
        || !location(npc, context.runtime.town, context.runtime.area)
        || selected.job >= 16
        || count == 0
        || count > limit(item)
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
    let gold = i64::from(crate::ordinary3_pickup::wallet(&state, "gold"));
    let cost = count * price;
    if gold < cost {
        return reject();
    }
    let mut bag = crate::period_inventory::effective_inventory(&state, context.now);
    if bag.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return reject();
    }
    // Original PlaceInBag chooses a merge by physical StackCapacity first.
    // The distinct per-offer limit is checked only after choosing the slot.
    let at = bag.iter().position(|i| {
        i.1 == item
            && i.2 <= capacity(item) - count
            && position(&state, item, i.0)
            && !terranium_sale::locked_for_craft(&state, i.0)
    });
    let (slot, total) = if let Some(at) = at {
        bag[at].2 += count;
        (bag[at].0, bag[at].2)
    } else {
        let range = if material(item) { 121..=176 } else { 65..=120 };
        let Some(slot) = range.chain(3..=8).find(|slot| {
            position(&state, item, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        }) else {
            return reject();
        };
        bag.push((slot, item, count));
        (slot, count)
    };
    if total > limit(item) {
        return reject();
    }
    state["gold"] = json!(gold - cost);
    let order = state.clone();
    let maximum = crate::repair_catalog::max_durability(item as u32)?;
    let Some(mut row) = crate::tutorial_flags::write_received_items(
        &runtime,
        state,
        &bag,
        context.now,
        |new_item| (new_item == item).then_some(maximum),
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
            .map_err(|_| StoreError::InvalidRecord)?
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
