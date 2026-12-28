//! Native ordinary profession machine maintenance, independent of combat
//! extraction and production. Cost and durability come from the server's
//! current profession record, never from the request.
use crate::store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError};
use crate::town_entry::EntryPacket;
use serde_json::{Value, json};
use std::collections::BTreeSet;
const CAPS: [i32; 11] = [300, 300, 300, 300, 300, 300, 300, 400, 500, 600, 700];
const REPAIR: [i32; 11] = [
    10000, 15000, 20000, 25000, 30000, 40000, 50000, 50000, 50000, 60000, 60000,
];
const UPGRADE: [i32; 11] = [
    0, 30000, 50000, 100000, 150000, 200000, 250000, 300000, 400000, 500000, 600000,
];
const COUPON: i64 = 2610045;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn number(state: &Value, key: &str, default: i32) -> Result<i32, StoreError> {
    state
        .get(key)
        .filter(|v| !v.is_null())
        .map_or(Some(default), |v| {
            v.as_i64().and_then(|v| i32::try_from(v).ok())
        })
        .ok_or_else(invalid)
}
/// Source N205 carries the actual learned recipes, profession machine level
/// and durability. Sorting is part of the source projection, not a save.
pub(crate) fn details(state: &Value) -> Result<Vec<u8>, StoreError> {
    let Some(job) = state.get("expert_job").filter(|v| !v.is_null()) else {
        return Ok(vec![0, 0]);
    };
    if !job.is_object() {
        return Err(invalid());
    }
    let id = u8::try_from(number(job, "id", 0)?).map_err(|_| invalid())?;
    if id > 4 {
        return Err(invalid());
    }
    let giveups = u8::try_from(number(job, "giveups", 0)?).map_err(|_| invalid())?;
    let mut body = vec![giveups, id];
    if matches!(id, 1 | 2 | 4) {
        let mut ids = BTreeSet::new();
        if let Some(recipes) = job.get("recipes").filter(|v| !v.is_null()) {
            let recipes = recipes.as_array().ok_or_else(invalid)?;
            for value in recipes {
                let r = value
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .filter(|v| *v > 0)
                    .ok_or_else(invalid)?;
                ids.insert(r as u32);
            }
        }
        body.push(u8::try_from(ids.len()).map_err(|_| invalid())?);
        for id in ids {
            body.extend(id.to_le_bytes());
        }
        if id == 1 {
            body.push(0);
        }
    }
    if matches!(id, 1 | 3) {
        for (name, default) in [("machine_level", 1), ("durability", 0)] {
            let v = u32::try_from(number(job, name, default)?).map_err(|_| invalid())?;
            body.extend(v.to_le_bytes());
        }
    }
    Ok(body)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn plan(row: &CharacterRecord, op: u16, now: i64) -> Result<Option<CharacterRecord>, StoreError> {
    let mut state = row.state()?;
    let Some(job) = state.get("expert_job").filter(|v| v.is_object()) else {
        return Ok(None);
    };
    let id = number(job, "id", 0)?;
    let machine = number(job, "machine_level", 0)?;
    let rank = number(job, "level", 0)?;
    let uses = number(job, "durability", 0)?;
    if !matches!(id, 1 | 3) || !(1..=11).contains(&machine) || machine > rank || uses < 0 {
        return Ok(None);
    }
    let index = (machine - 1) as usize;
    match op {
        236 | 240 => {
            let (price, capacity, next_machine) = if op == 240 {
                if id != 3 || machine >= rank || machine >= 11 {
                    return Ok(None);
                }
                (UPGRADE[index + 1], CAPS[index + 1], machine + 1)
            } else {
                if uses >= CAPS[index] {
                    return Ok(None);
                }
                (REPAIR[index], CAPS[index], machine)
            };
            let gold = crate::ordinary3_pickup::wallet(&state, "gold");
            if gold < price {
                return Ok(None);
            }
            if op == 240 {
                state["expert_job"]["machine_level"] = json!(next_machine);
            }
            state["expert_job"]["durability"] = json!(capacity);
            state["gold"] = json!(gold - price);
        }
        603 => {
            if id != 3 || row.level < 80 || uses >= CAPS[index] {
                return Ok(None);
            }
            let mut bag = crate::tutorial_flags::inventory(&state, now);
            // Original ConsumeQuestItems walks reverse effective bag order,
            // skipping locked rows. It does not constrain this coupon's tab.
            let Some(at) = bag.iter().rposition(|e| {
                e.1 == COUPON && e.2 > 0 && !crate::tutorial_flags::locked(&state, e.0)
            }) else {
                return Ok(None);
            };
            if bag[at].2 == 1 {
                bag.remove(at);
            } else {
                bag[at].2 -= 1;
            }
            state["expert_job"]["durability"] = json!(CAPS[index]);
            state = crate::period_inventory::write_remaining_inventory(&state, &bag, now)?;
        }
        _ => return Ok(None),
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    op: u16,
    body: &[u8],
    context: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = || Outcome {
        prepared: None,
        packets: vec![packet(1, op, vec![0, 20, 0])],
    };
    let Some(selected) =
        selected.filter(|_| context.current && context.phase == "Town" && body.is_empty())
    else {
        return Ok(deny());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(deny());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
    {
        return Ok(deny());
    }
    let before = row.state()?;
    let Some(next) = plan(&row, op, context.now)? else {
        return Ok(deny());
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &next).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, context.now)
        })?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(err) => return Err(err),
    };
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, context.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, context.now);
    let new = crate::tutorial_flags::inventory(&after, context.now);
    let mut packets = Vec::new();
    if op == 603 {
        for slot in old
            .iter()
            .chain(new.iter())
            .map(|e| e.0)
            .collect::<BTreeSet<_>>()
        {
            let prior = old.iter().find(|e| e.0 == slot);
            let next = new.iter().find(|e| e.0 == slot);
            if prior == next {
                continue;
            }
            let (item, count) = next.map_or((i64::from(u32::MAX), 0), |e| (e.1, e.2));
            packets.push(packet(
                0,
                14,
                crate::ordinary3_pickup::item_update(&after, slot, item, count, 0)?,
            ));
        }
    }
    let gold = crate::ordinary3_pickup::wallet(&after, "gold");
    if gold != crate::ordinary3_pickup::wallet(&before, "gold") {
        let wallet = dof100_wire::GoldWallet14::new(gold as u32).map_err(|_| invalid())?;
        packets.push(packet(0, 14, wallet.encode().to_vec()));
    }
    let mut ack = vec![1];
    if op != 603 {
        ack.extend((gold as u32).to_le_bytes());
        if op == 240 {
            ack.extend((number(&after["expert_job"], "machine_level", 0)? as u32).to_le_bytes());
        }
        ack.extend((number(&after["expert_job"], "durability", 0)? as u32).to_le_bytes());
    }
    packets.push(packet(1, op, ack));
    packets.push(packet(0, 205, details(&after)?));
    let progress = crate::quest_progress::NativeQuestProgressView::new(
        &runtime,
        crate::quests::NativeQuestCatalog::pinned()?,
        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
        context.now,
    )?;
    packets.push(packet(0, 561, progress.active561()?));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
pub(crate) fn metadata() -> Value {
    json!({"DurabilityCaps":CAPS,"RepairPrices":REPAIR,"UpgradePrices":UPGRADE})
}
