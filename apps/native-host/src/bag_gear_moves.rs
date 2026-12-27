//! Native C19 bag-only exchange for the pinned low-ID ordinary equipment
//! family. Two positions represent distinct instances even when templates
//! are identical. The wearing (list3/17) transaction and its actor packets
//! deliberately remain separate.
use crate::{
    personal_cargo::PersonalMoveResult,
    skill_switch_projection::{SwitchLoadout, SwitchPart},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GearCatalog {
    equipment: BTreeSet<u32>,
}
fn gear(item: i64) -> bool {
    static GEAR: OnceLock<GearCatalog> = OnceLock::new();
    (10000..1_000_000).contains(&item)
        && GEAR
            .get_or_init(|| {
                serde_json::from_str(include_str!(
                    "../resources/native-entry/mailbox-item-kinds.json"
                ))
                .expect("pinned gear")
            })
            .equipment
            .contains(&(item as u32))
}
fn code(v: u32) -> i64 {
    if v == u32::MAX { 0 } else { i64::from(v) }
}
#[derive(Clone, Copy)]
pub struct GearRequest {
    first: u16,
    first_code: u32,
    second: u16,
    second_code: u32,
    count: u32,
}
pub fn parse_request(body: &[u8]) -> Option<GearRequest> {
    if body.len() != 28 || body[0] != 0 || body[11] != 0 {
        return None;
    }
    let first_code = u32::from_le_bytes(body[3..7].try_into().ok()?);
    let second_code = u32::from_le_bytes(body[14..18].try_into().ok()?);
    let a = code(first_code);
    let b = code(second_code);
    if !(gear(a) || gear(b)) || !(a == 0 || gear(a)) || !(b == 0 || gear(b)) {
        return None;
    }
    Some(GearRequest {
        first: u16::from_le_bytes(body[1..3].try_into().ok()?),
        first_code,
        second: u16::from_le_bytes(body[12..14].try_into().ok()?),
        second_code,
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
}
fn allowed(state: &Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (9..=40 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
fn has_worn(state: &Value, slot: i32, now: i64) -> bool {
    if !(0..=25).contains(&slot) && slot != 32 {
        return false;
    }
    state
        .get("equipment")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().any(|r| {
                let Some(cells) = r.as_array() else {
                    return false;
                };
                let values = cells.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
                values.len() == 2
                    && values[0] == i64::from(slot)
                    && values[1] > 0
                    && !crate::craft::growth_expired(state, 65536 + slot, values[1], now)
            })
        })
}
/// Original TransferEquipmentRecords. A bare legacy worn seal/durability
/// has priority only when that bag position was actually empty.
fn swap_attributes(
    state: &Value,
    next: &mut Value,
    first: i32,
    second: i32,
    occupied_a: bool,
    occupied_b: bool,
    now: i64,
) -> bool {
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(map) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = map.as_object_mut() else {
            return false;
        };
        if matches!(name, "unsealed" | "durability") {
            for (slot, occupied) in [(first, occupied_a), (second, occupied_b)] {
                if occupied || !has_worn(state, slot, now) {
                    continue;
                }
                let legacy = slot.to_string();
                let canonical = (65536 + slot).to_string();
                if map.get(&canonical).is_some_and(|v| !v.is_null()) {
                    continue;
                }
                if let Some(old) = map.get(&legacy).filter(|v| !v.is_null()).cloned() {
                    map.retain(|key, _| key != &legacy);
                    map.insert(canonical, old);
                }
            }
        }
        let a = first.to_string();
        let b = second.to_string();
        let from_a = occupied_a
            .then(|| map.get(&a).filter(|v| !v.is_null()).cloned())
            .flatten();
        let from_b = occupied_b
            .then(|| map.get(&b).filter(|v| !v.is_null()).cloned())
            .flatten();
        // JsonObject removes in place. Preserve unrelated raw property order.
        map.retain(|key, _| key != &a && key != &b);
        if let Some(value) = from_a {
            map.insert(b, value);
        }
        if let Some(value) = from_b {
            map.insert(a, value);
        }
    }
    true
}
fn swap_dates(state: &Value, next: &mut Value, first: i32, second: i32) -> bool {
    const KEY: &str = "adventure_item_expiry";
    if state.get(KEY).is_none() && next.get(KEY).is_none() {
        return true;
    }
    let first = first.to_string();
    let second = second.to_string();
    let a = state
        .get(KEY)
        .and_then(|v| v.get(&first))
        .filter(|v| !v.is_null())
        .cloned();
    let b = state
        .get(KEY)
        .and_then(|v| v.get(&second))
        .filter(|v| !v.is_null())
        .cloned();
    if next.get(KEY).is_none_or(Value::is_null) {
        next[KEY] = json!({});
    }
    let Some(map) = next[KEY].as_object_mut() else {
        return false;
    };
    let mut ordered = serde_json::Map::new();
    if let Some(original) = state.get(KEY).and_then(Value::as_object) {
        for key in original.keys() {
            if key != &first
                && key != &second
                && let Some(value) = map.get(key)
            {
                ordered.insert(key.clone(), value.clone());
            }
        }
    }
    for (key, value) in map.iter() {
        if key != &first && key != &second && !ordered.contains_key(key) {
            ordered.insert(key.clone(), value.clone());
        }
    }
    if let Some(a) = a {
        ordered.insert(second, a);
    }
    if let Some(b) = b {
        ordered.insert(first, b);
    }
    if ordered.is_empty() {
        next.as_object_mut()
            .expect("object")
            .retain(|key, _| key != KEY);
    } else {
        *map = ordered;
    }
    true
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoredSwitch {
    #[serde(default)]
    skill: u16,
    #[serde(default)]
    parts: Option<Vec<Option<SwitchPart>>>,
}
/// Source SkillSwitchCN.Move swaps physical references before the ordinary
/// CommitCharacterState missing-parts filter. Never copy or grant equipment.
fn move_switch(state: &mut Value, first: u16, second: u16) -> Result<(), StoreError> {
    let Some(raw) = state.get("skill_switch_cn") else {
        return Ok(());
    };
    let Ok(data) = serde_json::from_value::<StoredSwitch>(raw.clone()) else {
        return Ok(());
    };
    let Some(mut parts) = data
        .parts
        .and_then(|p| p.into_iter().collect::<Option<Vec<_>>>())
    else {
        return Ok(());
    };
    for part in &mut parts {
        if part.list == 0 && part.slot == first {
            part.slot = second;
        } else if part.list == 0 && part.slot == second {
            part.slot = first;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(SwitchLoadout {
        skill: data.skill,
        parts,
    })
    .map_err(|_| StoreError::InvalidRecord)?;
    Ok(())
}
enum Plan {
    Reject(bool),
    Unsupported,
    Changed {
        character: CharacterRecord,
        move_value: u32,
    },
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: GearRequest,
    now: i64,
) -> Result<Plan, StoreError> {
    let first = i32::from(request.first);
    let second = i32::from(request.second);
    if first == second {
        return Ok(Plan::Reject(false));
    }
    let state = crate::selection_switch::commit_view(snapshot, row)?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let a = bag
        .iter()
        .find(|r| r.0 == first)
        .copied()
        .unwrap_or((first, 0, 0));
    let b = bag
        .iter()
        .find(|r| r.0 == second)
        .copied()
        .unwrap_or((second, 0, 0));
    if a.1 <= 0 && b.1 <= 0 {
        return Ok(Plan::Reject(false));
    }
    if bag.iter().filter(|r| r.0 == first).count() > 1
        || bag.iter().filter(|r| r.0 == second).count() > 1
    {
        return Ok(Plan::Reject(false));
    }
    if code(request.first_code) != a.1 || code(request.second_code) != b.1 {
        return Ok(Plan::Reject(true));
    }
    if !(a.1 == 0 || gear(a.1)) || !(b.1 == 0 || gear(b.1)) {
        return Ok(Plan::Unsupported);
    }
    if first < 3
        || second < 3
        || (a.1 > 0 && !allowed(&state, second))
        || (b.1 > 0 && !allowed(&state, first))
        || crate::tutorial_flags::locked(&state, first)
        || crate::tutorial_flags::locked(&state, second)
        || request.count > 1
        || (a.1 > 0 && a.2 != 1)
        || (b.1 > 0 && b.2 != 1)
    {
        return Ok(Plan::Reject(false));
    }
    bag.retain(|r| r.0 != first && r.0 != second);
    if a.1 > 0 {
        bag.push((second, a.1, a.2));
    }
    if b.1 > 0 {
        bag.push((first, b.1, b.2));
    }
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Plan::Reject(false));
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    if !swap_dates(&state, &mut next, first, second)
        || !swap_attributes(&state, &mut next, first, second, a.1 > 0, b.1 > 0, now)
    {
        return Ok(Plan::Reject(false));
    }
    move_switch(&mut next, request.first, request.second)?;
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag {
        return Ok(Plan::Reject(false));
    }
    let character = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    Ok(Plan::Changed {
        character,
        move_value: if b.1 > 0 { 0 } else { request.count },
    })
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
// The source's post-dispatch SyncSwitchChanges publishes only changes in
// the live eligible loadout, not every raw reference move.
fn switch_delta(
    before: &CharacterRecord,
    saved: &PreparedSessionCommand,
    phase: &str,
    now: i64,
) -> Result<Option<EntryPacket>, StoreError> {
    if phase != "Town"
        || before.state_json == saved.character.state_json
        || !before.state_json.contains("\"skill_switch_cn\"")
    {
        return Ok(None);
    }
    let premium =
        crate::premium_state::PremiumView::read(&saved.snapshot.globals, &before.account_id)?;
    let old = crate::skill_switch_projection::active_switch(before, now, premium.active(22, now))?;
    let next = crate::skill_switch_projection::active_switch(
        &saved.character,
        now,
        premium.active(22, now),
    )?;
    if old.skill != next.skill {
        return Ok(Some(packet(
            0,
            1361,
            crate::skill_switch_projection::inventory_body(&next)?,
        )));
    }
    let mut body = vec![0];
    for part in &old.parts {
        if !next.parts.iter().any(|p| p.target == part.target) {
            body.extend([0, part.target, 49]);
            body.extend(u16::MAX.to_le_bytes());
        }
    }
    for part in &next.parts {
        if !old.parts.contains(part) {
            body.extend([1, part.target, part.list]);
            body.extend(part.slot.to_le_bytes());
        }
    }
    if body.len() == 1 {
        return Ok(None);
    }
    body[0] = ((body.len() - 1) / 5) as u8;
    Ok(Some(packet(0, 1360, body)))
}

pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    request: GearRequest,
    now: i64,
) -> Result<Option<PersonalMoveResult>, StoreError> {
    let mut fail = vec![0];
    fail.extend(2u16.to_le_bytes());
    fail.extend([0, 0]);
    fail.extend(request.first_code.to_le_bytes());
    let reject = || PersonalMoveResult {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
    };
    let Some(selected) = selected else {
        return Ok(Some(reject()));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(Some(reject()));
    };
    let planned = if row == selected {
        plan(&snapshot, row, request, now)?
    } else {
        match plan(&snapshot, selected, request, now) {
            Ok(Plan::Reject(resync)) => Plan::Reject(resync),
            Ok(Plan::Unsupported) => Plan::Unsupported,
            _ => Plan::Reject(false),
        }
    };
    match planned {
        Plan::Unsupported => Ok(None),
        Plan::Reject(resync) => {
            let mut result = reject();
            if resync {
                result.packets.push(packet(
                    0,
                    13,
                    crate::inventory::main_bag_body(&snapshot, row, now)?,
                ));
                result.packets.push(packet(
                    0,
                    13,
                    crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?.0,
                ));
                result.prepared = Some(PreparedSessionCommand {
                    snapshot: snapshot.clone(),
                    character: row.clone(),
                    packets: Vec::new(),
                });
            }
            Ok(Some(result))
        }
        Plan::Changed {
            character,
            move_value,
        } => {
            let Ok(saved) =
                store.save_native_world_stage(&snapshot, &character, &snapshot.globals, true)
            else {
                return Ok(Some(reject()));
            };
            let mut ack = vec![1, 0];
            ack.extend(request.first.to_le_bytes());
            ack.extend(move_value.to_le_bytes());
            ack.push(0);
            ack.extend(request.second.to_le_bytes());
            let mut packets = vec![
                packet(1, 19, ack),
                packet(
                    0,
                    13,
                    crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?,
                ),
            ];
            if let Some(delta) = switch_delta(row, &saved, phase, now)? {
                packets.push(delta);
            }
            Ok(Some(PersonalMoveResult {
                prepared: Some(saved),
                packets,
            }))
        }
    }
}
