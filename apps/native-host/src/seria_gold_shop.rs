//! Original Seria shop 15 gold SKUs only (R003 ordinary subroute).
//! Coloured cube exchange, event Danjin products and unrelated SKUs are deferred.
use crate::{
    level_gold_shop,
    store::{NativeMysqlStore, StoreError},
    terranium_purchase::{self, Outcome},
    terranium_sale::{self, Context},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const NPC: u32 = 2;
const SHOP: u32 = 15;
const TITLE: i64 = 400330062;
const ROOM_FEEDBACK: &str = "赛丽亚 · 请在普通城镇的赛丽亚房间购买，未扣材料或金币。";
const BUY_FEEDBACK: &str = "赛丽亚 · 请检查购买数量、未锁定材料、金币和背包空间，未扣材料或金币。";
fn price(item: i64) -> Option<i64> {
    match item {
        1106 | 1112 => Some(100),
        1107 | 1113 => Some(200),
        1108 | 1114 => Some(400),
        2680313 | 2680314 | 2680328 | 2680329 => Some(100),
        TITLE => Some(1),
        _ => None,
    }
}
fn gift(item: i64) -> bool {
    matches!(item, 2680313 | 2680314 | 2680328 | 2680329)
}
fn capacity(item: i64) -> i64 {
    if gift(item) {
        1000
    } else {
        i64::from(i32::MAX)
    }
}
pub(crate) fn request(body: &[u8]) -> bool {
    if body.len() != 17 || body[16] != 0 {
        return false;
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    price(item).is_some() && matches!((shop, npc), (SHOP, NPC) | (SHOP, 0) | (0, NPC))
}
fn stage(state: &Value) -> i32 {
    state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3)
}
fn position(state: &Value, item: i64, slot: i32) -> bool {
    if item == TITLE {
        (9..=40 + stage(state) * 8).contains(&slot)
    } else if gift(item) {
        terranium_sale::material_slot(state, slot)
    } else {
        (65..=96 + stage(state) * 8).contains(&slot) || (3..=8).contains(&slot)
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    context: &Context<'_>,
    body: &[u8],
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let plain = || Ok(terranium_purchase::plain_shop_denial());
    let reject = || terranium_purchase::shop_feedback_denial(BUY_FEEDBACK);
    let Some(selected) = context.selected.filter(|_| context.owner) else {
        return plain();
    };
    if !request(body)
        || u32::from_le_bytes(body[8..12].try_into().unwrap()) != SHOP
        || u32::from_le_bytes(body[12..16].try_into().unwrap()) != NPC
        || context.runtime.phase != "Town"
    {
        return plain();
    }
    if context.runtime.town != 38 || context.runtime.area != 1 {
        return terranium_purchase::shop_feedback_denial(ROOM_FEEDBACK);
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let Some(price) = price(item) else {
        return plain();
    };
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    if selected.level < 1
        || count == 0
        || count > i64::from(u16::MAX)
        || count > capacity(item)
        || item == TITLE && count != 1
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
    // PlaceInBag respects explicit original equipment, material, ordinary and
    // quick positions, including the separate one-copy title.
    let at = if item == TITLE {
        None
    } else {
        bag.iter().position(|i| {
            i.1 == item
                && i.2 <= capacity(item) - count
                && position(&state, item, i.0)
                && !terranium_sale::locked_for_craft(&state, i.0)
        })
    };
    let (slot, total) = if let Some(at) = at {
        bag[at].2 += count;
        (bag[at].0, bag[at].2)
    } else {
        let free = |slot: &i32| {
            position(&state, item, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        };
        let Some(slot) = (if item == TITLE {
            (9..=64).find(free)
        } else if gift(item) {
            (121..=176).find(free)
        } else {
            (65..=120).chain(3..=8).find(free)
        }) else {
            return reject();
        };
        bag.push((slot, item, count));
        (slot, count)
    };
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
    send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    // Source HandleDaphneBuy has the same bare ACK, deltas, Gold wallet and
    // conditional NPC/collection quest tail for these ordinary gold SKUs.
    level_gold_shop::publish(outcome, now, send)
}
