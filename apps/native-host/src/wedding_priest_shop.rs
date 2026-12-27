//! Original wedding priest's two ordinary purchases only (R003 subroute).
//! This does not create relationships, finish quests, or create a trial run.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::NativeQuestCatalog,
    store::{NativeMysqlStore, StoreError},
    terranium_purchase::{self, Outcome},
    terranium_sale::{self, Context},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
const NPC: u32 = 20013;
const SHOP: u32 = 1208;
const BOX: i64 = 10002616;
const DOLL: i64 = 10002610;
const MATERIAL: i64 = 10002617;
const BOX_FAIL: &str = "大司祭 · 每箱 10000 金币，请检查距离、金币和背包空位。未扣金币。";
const DOLL_FAIL: &str =
    "大司祭 · 每个心意娃娃需要 5 个未锁定的绝情娃娃，请检查距离和材料栏空位。未扣材料。";

pub(crate) struct WeddingOutcome {
    pub core: Outcome,
    receipt: Option<(i32, i64, i64)>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn request(body: &[u8]) -> bool {
    if body.len() != 17 || body[16] != 0 {
        return false;
    }
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let shop = u32::from_le_bytes(body[8..12].try_into().unwrap());
    let npc = u32::from_le_bytes(body[12..16].try_into().unwrap());
    matches!(item, BOX | DOLL) && matches!((shop, npc), (SHOP, NPC) | (SHOP, 0) | (0, NPC))
}
fn position(state: &Value, item: i64, slot: i32) -> bool {
    if item == DOLL {
        return terranium_sale::material_slot(state, slot);
    }
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (65..=96 + stage * 8).contains(&slot) || (3..=8).contains(&slot)
}
fn clear_paid_slot(state: &mut Value, slot: i32) -> bool {
    let key = slot.to_string();
    for field in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        if let Some(value) = state.get_mut(field).filter(|v| !v.is_null()) {
            let Some(map) = value.as_object_mut() else {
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
) -> Result<WeddingOutcome, StoreError> {
    let plain = || {
        Ok(WeddingOutcome {
            core: terranium_purchase::plain_shop_denial(),
            receipt: None,
        })
    };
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
    let item = i64::from(u32::from_le_bytes(body[..4].try_into().unwrap()));
    let feedback = if item == BOX { BOX_FAIL } else { DOLL_FAIL };
    let reject = || {
        Ok(WeddingOutcome {
            core: terranium_purchase::shop_feedback_denial(feedback)?,
            receipt: None,
        })
    };
    if context.runtime.town != 39
        || context.runtime.area != 0
        || (i64::from(context.runtime.x) - 2306).abs() > 150
        || (i64::from(context.runtime.y) - 156).abs() > 100
    {
        return reject();
    }
    let count = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
    let cap = if item == DOLL {
        1000
    } else {
        i64::from(i32::MAX)
    };
    if count == 0 || count > i64::from(u16::MAX) || count > cap {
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
    let mut gold = i64::from(crate::ordinary3_pickup::wallet(&state, "gold"));
    let mut bag = crate::period_inventory::effective_inventory(&state, context.now);
    // A corrupt duplicate prior position cannot produce the source sorted
    // SingleOrDefault craft receipt. Do not consume from such a malformed bag.
    if bag
        .iter()
        .map(|i| i.0)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        != bag.len()
    {
        return reject();
    }
    if item == BOX {
        let cost = count * 10000;
        if gold < cost {
            return reject();
        }
        gold -= cost;
    } else {
        // The source ConsumeQuestItems pays the last matching unlocked copy
        // first. It deliberately does not filter an old matching copy by tab.
        let original = bag
            .iter()
            .filter(|i| i.1 == MATERIAL)
            .map(|i| i.0)
            .collect::<Vec<_>>();
        let mut remaining = count * 5;
        for at in (0..bag.len()).rev() {
            if remaining == 0 {
                break;
            }
            if bag[at].1 != MATERIAL || terranium_sale::locked_for_craft(&state, bag[at].0) {
                continue;
            }
            let paid = remaining.min(bag[at].2);
            remaining -= paid;
            if paid == bag[at].2 {
                bag.remove(at);
            } else {
                bag[at].2 -= paid;
            }
        }
        if remaining != 0 {
            return reject();
        }
        for slot in original {
            if !bag.iter().any(|i| i.0 == slot) && !clear_paid_slot(&mut state, slot) {
                return reject();
            }
        }
    }
    let (slot, total) = if let Some(at) = bag.iter().position(|i| {
        i.1 == item
            && i.2 <= cap - count
            && position(&state, item, i.0)
            && !terranium_sale::locked_for_craft(&state, i.0)
    }) {
        bag[at].2 += count;
        (bag[at].0, bag[at].2)
    } else {
        let free = |slot: &i32| {
            position(&state, item, *slot)
                && !terranium_sale::locked_for_craft(&state, *slot)
                && !bag.iter().any(|i| i.0 == *slot)
        };
        let Some(slot) = (if item == DOLL {
            (121..=176).find(free)
        } else {
            (65..=120).chain(3..=8).find(free)
        }) else {
            return reject();
        };
        bag.push((slot, item, count));
        (slot, count)
    };
    state["gold"] = json!(gold);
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
        Ok(saved) => Ok(WeddingOutcome {
            core: terranium_purchase::shop_receipt(saved, before, slot, item, total),
            receipt: Some((slot, item, count)),
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            reject()
        }
        Err(e) => Err(e),
    }
}
pub(crate) fn publish(
    outcome: WeddingOutcome,
    now: i64,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let extra = outcome
        .core
        .saved
        .as_ref()
        .map(|s| (s.snapshot.clone(), s.character.clone()));
    terranium_purchase::publish(outcome.core, now, &mut send)?;
    let Some((snapshot, saved)) = extra else {
        return Ok(());
    };
    let (slot, item, count) = outcome.receipt.ok_or_else(invalid)?;
    let name = if item == BOX {
        "真爱考验箱"
    } else {
        "心意娃娃"
    };
    let tab = if (3..=8).contains(&slot) {
        "快捷栏"
    } else if (65..=120).contains(&slot) {
        "消耗品栏"
    } else {
        "材料栏"
    };
    let message = format!("大司祭 · {name} ×{count} 已放入{tab}");
    for short in [false, true] {
        send(EntryPacket {
            class: 0,
            opcode: 488,
            body: crate::town_entry::activity_body(&message, short)?,
            compressed: false,
        })?;
    }
    let runtime = crate::inventory::runtime_row(&snapshot, &saved, now)?;
    let state = runtime.state()?;
    let accepted = crate::quests::accepted_ids(&state)?;
    let quest_packet = || -> Result<EntryPacket, StoreError> {
        let view = NativeQuestProgressView::new(
            &runtime,
            NativeQuestCatalog::pinned()?,
            NativeQuestProgressCatalog::pinned()?,
            now,
        )?;
        Ok(EntryPacket {
            class: 0,
            opcode: 561,
            body: view.active561()?,
            compressed: false,
        })
    };
    // The specific wedding receipt publishes 20738 before the wallet. The
    // source generic collection condition then republishes it after Gold.
    if accepted.contains(&20738) {
        send(quest_packet()?)?;
    }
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
    if !accepted.is_empty() {
        let catalog = NativeQuestProgressCatalog::pinned()?;
        if accepted
            .iter()
            .any(|id| catalog.is_npc_or_collection_objective(*id))
        {
            send(quest_packet()?)?;
        }
    }
    Ok(())
}
