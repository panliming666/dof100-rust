//! Original ordinary C22 item sale: current-owner fresh row, one Gold/bag CAS.
use crate::{
    craft::CraftState,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};

#[cfg(test)]
#[path = "temporary_relic_sale/craft_key_tests.rs"]
mod craft_key_tests;

const CATALOG: &[u8] = include_bytes!("../resources/native-entry/ordinary-sale.bin.gz");
// Source planner export pin; updated only after actual original source Actions.
const CATALOG_SHA256: &str = "4691235461b3b92ca4b5919845fc6e2f9b16da957a2e62cb250aecd4d99e93e9";
#[derive(Clone, Copy)]
struct Rule {
    item: u32,
    price: i32,
    gear: bool,
    legacy_only: bool,
}
static RULES: OnceLock<Result<Vec<Rule>, StoreError>> = OnceLock::new();
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn rules() -> Result<&'static [Rule], StoreError> {
    RULES
        .get_or_init(|| {
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(CATALOG)
                .take(10_000_012)
                .read_to_end(&mut raw)
                .map_err(|_| invalid())?;
            if raw.len() < 12
                || &raw[..4] != b"NSC1"
                || raw[4..8] != 1u32.to_le_bytes()
                || format!("{:x}", Sha256::digest(&raw)) != CATALOG_SHA256
            {
                return Err(invalid());
            }
            let count = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
            if count == 0 || count > 1_000_000 || raw.len() != 12 + count * 10 {
                return Err(invalid());
            }
            let mut result = Vec::with_capacity(count);
            for raw in raw[12..].chunks_exact(10) {
                let item = u32::from_le_bytes(raw[..4].try_into().unwrap());
                let price = i32::from_le_bytes(raw[4..8].try_into().unwrap());
                if item == 0
                    || price < 0
                    || raw[8] > 1
                    || raw[9] > 1
                    || result.last().is_some_and(|r: &Rule| r.item >= item)
                {
                    return Err(invalid());
                }
                result.push(Rule {
                    item,
                    price,
                    gear: raw[8] != 0,
                    legacy_only: raw[9] != 0,
                });
            }
            Ok(result)
        })
        .as_deref()
        .map_err(|e| *e)
}
fn rule(item: i64) -> Result<Option<Rule>, StoreError> {
    let Ok(item) = u32::try_from(item) else {
        return Ok(None);
    };
    if crate::campaign86::expedition::active(i64::from(item)) {
        return Ok(Some(Rule {
            item,
            price: crate::campaign86::expedition::NPC_PRICE,
            gear: false,
            legacy_only: true,
        }));
    }
    let rows = rules()?;
    Ok(rows
        .binary_search_by_key(&item, |r| r.item)
        .ok()
        .map(|i| rows[i]))
}
#[derive(Clone, Copy)]
pub(crate) struct Line {
    pub(crate) slot: u16,
    pub(crate) count: u32,
}
fn parse(body: &[u8]) -> Option<Vec<Line>> {
    let count = usize::from(*body.get(8)?);
    if count == 0 || body.len() != 9 + 11 * count {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut lines = Vec::with_capacity(count);
    for raw in body[9..].chunks_exact(11) {
        let list = raw[0];
        let slot = u16::from_le_bytes(raw[1..3].try_into().unwrap());
        let count = u32::from_le_bytes(raw[3..7].try_into().unwrap());
        let checksum = u32::from_le_bytes(raw[7..11].try_into().unwrap());
        let expected = (u32::from(list)
            .wrapping_add(u32::from(slot))
            .wrapping_add(count))
        .wrapping_mul(2);
        if list != 0
            || count == 0
            || (checksum != expected && checksum != expected.wrapping_add(1))
            || !seen.insert(slot)
        {
            return None;
        }
        lines.push(Line { slot, count });
    }
    Some(lines)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub update_roster: bool,
}
fn reject() -> Outcome {
    Outcome {
        saved: None,
        update_roster: false,
        packets: vec![packet(1, 22, vec![0, 20, 0])],
    }
}
fn preparation_rejected(fd72: bool) -> Result<Outcome, StoreError> {
    let mut outcome = reject();
    if fd72 {
        let message = "本次未出售任何物品，请检查物品锁、可出售状态及数量。";
        for short in [false, true] {
            outcome.packets.push(packet(
                0,
                488,
                crate::town_entry::activity_body(message, short)?,
            ));
        }
    }
    Ok(outcome)
}
fn terranium_denied() -> Result<Outcome, StoreError> {
    let mut o = reject();
    let message = "时空石未售出。请在交易窗口单独出售，检查道具锁和每日 80 个的账号额度。";
    for short in [false, true] {
        o.packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body(message, short)?,
        ));
    }
    Ok(o)
}
fn remove_gear_metadata(state: &mut Value, slot: i32) {
    for field in ["unsealed", "durability", "change_ability"] {
        if let Some(map) = state.get_mut(field).and_then(Value::as_object_mut) {
            map.shift_remove(&slot.to_string());
        }
    }
}
fn crafting(state: &Value) -> Result<Vec<(i32, CraftState)>, StoreError> {
    let Some(raw) = state.get("equipment_craft").filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    raw.as_object()
        .ok_or_else(invalid)?
        .iter()
        .map(|(key, raw)| {
            let id = key.trim().parse::<i32>().map_err(|_| invalid())?;
            let value = serde_json::from_value::<CraftState>(raw.clone()).map_err(|_| invalid())?;
            Ok((id, value))
        })
        .collect()
}
fn source_crafting(state: &Value) -> Result<Vec<(i32, Option<CraftState>)>, StoreError> {
    let Some(raw) = state
        .get("equipment_craft")
        .filter(|value| !value.is_null())
    else {
        return Ok(Vec::new());
    };
    let mut rows: Vec<(i32, Option<CraftState>)> = Vec::new();
    for (key, value) in raw.as_object().ok_or_else(invalid)? {
        let key = key.parse::<i32>().map_err(|_| invalid())?;
        let value =
            serde_json::from_value::<Option<CraftState>>(value.clone()).map_err(|_| invalid())?;
        if let Some((_, previous)) = rows.iter_mut().find(|(position, _)| *position == key) {
            *previous = value;
        } else {
            rows.push((key, value));
        }
    }
    Ok(rows)
}
/// The source JSON object removes an entry without swapping a survivor.
pub(crate) fn preserve_order(before: &Value, after: &mut Value) {
    if let (Some(old), Some(new)) = (before.as_object(), after.as_object_mut()) {
        let mut ordered = serde_json::Map::new();
        for (key, previous) in old {
            if let Some(mut value) = new.shift_remove(key) {
                preserve_order(previous, &mut value);
                ordered.insert(key.clone(), value);
            }
        }
        ordered.append(new);
        *new = ordered;
    }
}
#[cfg(test)]
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    current_owner: bool,
    body: &[u8],
    now: i64,
) -> Result<Outcome, StoreError> {
    execute_with_terranium(store, selected, current_owner, body, now, None)
}
#[cfg(test)]
pub(crate) fn execute_with_terranium(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    current_owner: bool,
    body: &[u8],
    now: i64,
    terranium: Option<&crate::terranium_sale::Context<'_>>,
) -> Result<Outcome, StoreError> {
    execute_inner(store, selected, current_owner, body, now, terranium, false)
}
pub(crate) fn execute_fd72_with_terranium(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    current_owner: bool,
    body: &[u8],
    now: i64,
    terranium: Option<&crate::terranium_sale::Context<'_>>,
) -> Result<Outcome, StoreError> {
    execute_inner(store, selected, current_owner, body, now, terranium, true)
}
fn execute_inner(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    current_owner: bool,
    body: &[u8],
    now: i64,
    terranium: Option<&crate::terranium_sale::Context<'_>>,
    fd72: bool,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| current_owner) else {
        return Ok(reject());
    };
    let Some(lines) = parse(body) else {
        return Ok(reject());
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return Ok(reject());
    };
    // The source C22 intentionally uses FindCharacter, not a stale cached row.
    let fresh = match crate::selection_switch::source_selected_runtime(&snapshot, physical) {
        Ok(r) => r,
        Err(_) => return Ok(reject()),
    };
    let mut state = fresh.state()?;
    let mut bag = crate::period_inventory::effective_inventory(&state, now);
    // The real trading window is a separate source branch. Never substitute
    // the ordinary generic price for the stone.
    if bag
        .iter()
        .any(|i| i.1 == 10158700 && lines.iter().any(|l| i.0 == i32::from(l.slot)))
    {
        if let Some(context) = terranium
            && let Some(saved) = crate::terranium_sale::execute(
                store, &snapshot, physical, &fresh, context, body, &lines,
            )?
        {
            let gold = saved.character.state()?["gold"]
                .as_i64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(invalid)?;
            return Ok(sold(saved, &lines, gold, true));
        }
        return terranium_denied();
    }
    let crafts = if fd72 {
        source_crafting(&state)?
    } else {
        match crafting(&state) {
            Ok(rows) => rows
                .into_iter()
                .map(|(key, value)| (key, Some(value)))
                .collect(),
            Err(_) => return Ok(reject()),
        }
    };
    let gold = state["gold"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0) as i64;
    let mut total = 0i64;
    for line in &lines {
        let slot = i32::from(line.slot);
        if slot < 3
            || (177..=232).contains(&slot)
            || ["equipment_lock", "inventory_locks", "sort_lock"]
                .iter()
                .any(|name| {
                    state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
                        v.as_object()
                            .is_none_or(|m| m.contains_key(&slot.to_string()))
                    })
                })
            || bag.iter().filter(|i| i.0 == slot).count() != 1
        {
            return preparation_rejected(fd72);
        }
        let Some(index) = bag.iter().position(|i| i.0 == slot) else {
            return preparation_rejected(fd72);
        };
        let (_, item, held) = bag[index];
        if crate::campaign86::expedition::active(item)
            && (held > crate::campaign86::expedition::CAP
                || !crate::bag_protection::category_position_open(&state, line.slot, (121, 176)))
        {
            return preparation_rejected(fd72);
        }
        if held < i64::from(line.count)
            || (9..=64).contains(&slot)
                && crafts
                    .iter()
                    .find(|(key, _)| *key == slot)
                    .is_some_and(|(_, value)| {
                        value.as_ref().is_some_and(|craft| craft.fusion.is_some())
                    })
        {
            return preparation_rejected(fd72);
        }
        let Some(rule) = rule(item)? else {
            return preparation_rejected(fd72);
        };
        let free_relic = fd72
            && crate::temporary_relic_sale::free_relic(
                item,
                rule.gear,
                rule.price,
                crafts
                    .iter()
                    .find(|(key, _)| *key == slot)
                    .and_then(|(_, craft)| craft.as_ref()),
                now,
            )?;
        if (!free_relic && rule.price <= 0)
            || rule.legacy_only && !(121..=176).contains(&slot)
            || rule.gear && (line.count != 1 || held != 1)
        {
            return preparation_rejected(fd72);
        }
        let credit = i64::from(if free_relic { 0 } else { rule.price }) * i64::from(line.count);
        if credit > i64::from(i32::MAX) - gold - total {
            return preparation_rejected(fd72);
        }
        total += credit;
        if held > i64::from(line.count) {
            bag[index].2 -= i64::from(line.count);
        } else {
            bag.remove(index);
            if rule.gear {
                remove_gear_metadata(&mut state, slot);
            }
        }
    }
    // WithInventory applies exact source period/expiry stamps. Fail closed if
    // its original catch left the old bag intact: never credit a non-removal.
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    let mut expected = bag.clone();
    expected.sort_by_key(|i| i.0);
    let mut actual = crate::period_inventory::effective_inventory(&next, now);
    actual.sort_by_key(|i| i.0);
    if actual != expected {
        return Ok(reject());
    }
    // ForgetMissingCraft reserializes the typed source dictionary, including
    // the empty map. Preserve original insertion order of surviving keys.
    let mut kept = serde_json::Map::new();
    for (key, craft) in crafts {
        let keep = if key >= 65536 {
            true
        } else {
            let mut keep = false;
            for item in bag.iter().filter(|item| item.0 == key) {
                if item.1 == craft.as_ref().ok_or_else(invalid)?.item {
                    keep = true;
                    break;
                }
            }
            keep
        };
        if keep {
            kept.insert(
                key.to_string(),
                serde_json::to_value(craft).map_err(|_| invalid())?,
            );
        }
    }
    preserve_order(&state, &mut next);
    next["equipment_craft"] = Value::Object(kept);
    next["gold"] = json!(gold + total);
    let mut row = fresh.clone();
    row.state_json = if fd72 {
        crate::source_state_json::state(&next)?
    } else {
        next.to_string()
    };
    // The ordinary baseline cannot consume account fixed cubes/souls; only
    // a real legacy gold cube at its historical material slot is eligible.
    let row = match crate::selection_switch::source_selected_physical(&snapshot, &row)
        .and_then(|r| crate::selection_switch::commit_projection(&snapshot, physical, &r, now))
    {
        Ok(r) => r,
        Err(_) => return Ok(reject()),
    };
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &row) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    Ok(sold(saved, &lines, (gold + total) as u32, false))
}
fn sold(saved: PreparedSessionCommand, lines: &[Line], gold: u32, update_roster: bool) -> Outcome {
    let mut ack = vec![1];
    ack.extend(gold.to_le_bytes());
    ack.extend((lines.len() as u32).to_le_bytes());
    for line in lines {
        ack.push(0);
        ack.extend(line.slot.to_le_bytes());
        ack.extend(line.count.to_le_bytes());
    }
    Outcome {
        saved: Some(saved),
        packets: vec![packet(1, 22, ack)],
        update_roster,
    }
}
/// Source sends ACK first. A later N13 generation/send failure cannot undo the
/// already adopted durable row or Gold credit.
pub(crate) fn refresh(saved: &PreparedSessionCommand, now: i64) -> Result<EntryPacket, StoreError> {
    let mut bag = crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?;
    crate::craft::NativeCraftView::read(&saved.character.state()?)?
        .project_packet(0, 13, &mut bag)?;
    Ok(packet(0, 13, bag))
}

/// Publish the exact source post-commit prefix. Callers adopt Selected before
/// this function; no failed send can retry a storage commit.
#[cfg(test)]
pub(crate) fn publish(
    outcome: Outcome,
    now: i64,
    send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    publish_inner(outcome, now, false, send)
}
pub(crate) fn publish_fd72(
    outcome: Outcome,
    now: i64,
    send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    publish_inner(outcome, now, true, send)
}
fn publish_inner(
    outcome: Outcome,
    now: i64,
    fd72: bool,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    for packet in outcome.packets {
        send(packet)?;
    }
    if let Some(saved) = outcome.saved.as_ref() {
        send(refresh(saved, now)?)?;
        if fd72 {
            crate::bag_protection_replay::replay::<StoreError>(&saved.character.state_json, send)?;
        }
    }
    Ok(())
}
