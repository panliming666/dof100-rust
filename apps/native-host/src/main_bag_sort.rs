//! C20 main bag ordinary equipment and established non-equipment categories. No account-cargo or talisman routing.
use crate::{
    personal_cargo_sort::{
        SortResult, exact_triple, material_stack_capacity, redirect_material, slot_evidence,
        unmapped,
    },
    store::{CharacterRecord, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
type Row = (i32, i64, i64);
type Map = Vec<(i32, i32)>;
fn destination(map: &Map, key: i32) -> i32 {
    map.iter()
        .find(|(from, _)| *from == key)
        .expect("source mapping")
        .1
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn field(body: &[u8], at: &mut usize, tag: u8) -> Option<u32> {
    if *body.get(*at)? != tag {
        return None;
    }
    *at += 1;
    let mut result = 0;
    for shift in [0, 7, 14, 21, 28] {
        let x = *body.get(*at)?;
        *at += 1;
        if shift == 28 && x > 15 {
            return None;
        }
        result |= u32::from(x & 127) << shift;
        if x < 128 {
            return Some(result);
        }
    }
    None
}
pub fn request(body: &[u8]) -> Option<Option<(u32, u32)>> {
    if !(10..=22).contains(&body.len())
        || u32::from_le_bytes(body[..4].try_into().ok()?) as usize != body.len() - 4
    {
        return None;
    }
    let mut at = 4;
    if field(body, &mut at, 16) != Some(0) {
        return None;
    }
    Some((|| {
        let cat = field(body, &mut at, 24)?;
        let order = field(body, &mut at, 32)?;
        (at == body.len()).then_some((cat, order))
    })())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub fn ack(ok: bool) -> EntryPacket {
    let mut body = vec![u8::from(ok)];
    if !ok {
        body.extend([0, 0])
    }
    body.extend(4u32.to_le_bytes());
    body.extend([8, 0, 16, 0]);
    packet(1, 20, body)
}
fn mapping(ordered: &[Row], positions: &[i32]) -> Map {
    ordered
        .iter()
        .zip(positions)
        .map(|(r, &slot)| (r.0, slot))
        .collect()
}
fn reorder_map(before: &Value, after: &mut serde_json::Map<String, Value>) {
    if let Some(old) = before.as_object() {
        let mut ordered = serde_json::Map::new();
        for key in old.keys() {
            if let Some(value) = after.shift_remove(key) {
                ordered.insert(key.clone(), value);
            }
        }
        ordered.append(after);
        *after = ordered;
    }
}
fn move_attrs(state: &Value, next: &mut Value, map: &Map, now: i64) -> Result<(), StoreError> {
    for &(_, target) in map {
        if !map.iter().any(|(source, _)| *source == target)
            && !crate::tutorial_flags::clear_position(next, state, target, true, now)
        {
            return Err(invalid());
        }
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(raw) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let attrs = raw.as_object_mut().ok_or_else(invalid)?;
        // ClearBagPosition may have moved a legacy worn attribute.
        // Restore unaffected C# insertion order before applying this map.
        reorder_map(&state[name], attrs);
        let orig = map
            .iter()
            .map(|(key, _)| {
                attrs
                    .shift_remove(&key.to_string())
                    .filter(|v| !v.is_null())
            })
            .collect::<Vec<_>>();
        for ((_, target), value) in map.iter().zip(orig) {
            if let Some(v) = value {
                attrs.insert(target.to_string(), v);
            }
        }
    }
    Ok(())
}
fn move_expiry(state: &Value, next: &mut Value, map: &Map) -> Result<(), StoreError> {
    if state.get("adventure_item_expiry").is_none() && next.get("adventure_item_expiry").is_none() {
        return Ok(());
    }
    if next.get("adventure_item_expiry").is_none_or(Value::is_null) {
        next["adventure_item_expiry"] = json!({})
    }
    let attrs = next["adventure_item_expiry"]
        .as_object_mut()
        .ok_or_else(invalid)?;
    reorder_map(&state["adventure_item_expiry"], attrs);
    for (key, _) in map {
        attrs.shift_remove(&key.to_string());
    }
    for (key, target) in map {
        if let Some(entry) = state["adventure_item_expiry"]
            .get(key.to_string())
            .filter(|v| !v.is_null())
        {
            attrs.insert(target.to_string(), entry.clone());
        } else {
            attrs.shift_remove(&target.to_string());
        }
    }
    if attrs.is_empty() {
        next.as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("adventure_item_expiry");
    }
    Ok(())
}
enum Plan {
    Reject,
    NoChange,
    Save(Value, bool),
}
fn ordinary_gear_sort_safe(
    state: &Value,
    rows: &[Row],
    selected: &[Row],
    positions: &[i32],
    now: i64,
) -> bool {
    // The whole ordinary equipment tab must be recognized. Closed legacy
    // cells are preserved unless there is room for every selected instance.
    let keys = selected
        .iter()
        .map(|r| r.0)
        .chain(positions.iter().copied().take(selected.len()))
        .collect::<Vec<_>>();
    if selected.len() > positions.len()
        || !crate::main_bag_moves::gear_positions_known(state, &keys)
        || rows.iter().filter(|r| (9..=64).contains(&r.0)).any(|&r| {
            r.2 != 1
                || crate::ordinary_armor_catalog::sort_key(r.1).is_none()
                || !exact_triple(state, false, r)
        })
    {
        return false;
    }
    for &(slot, item, _) in selected {
        let key = slot.to_string();
        if let Some(craft) = state["equipment_craft"].get(&key).filter(|v| !v.is_null())
            && (craft["Item"].as_i64() != Some(item)
                || !craft["Fusion"].is_null()
                || !craft["Myth"].is_null()
                || craft
                    .get("GrowthUntil")
                    .is_some_and(|v| !v.is_null() && v.as_i64().is_none_or(|n| n > 0 && n <= now)))
        {
            return false;
        }
        if let Some(date) = state["adventure_item_expiry"]
            .get(&key)
            .filter(|v| !v.is_null())
            && !date.as_array().is_some_and(|a| {
                a.len() == 2
                    && a[0].as_i64() == Some(item)
                    && a[1].as_i64().is_some_and(|end| end > now)
            })
        {
            return false;
        }
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return false;
        }
    }
    for &target in positions.iter().take(selected.len()) {
        if !selected.iter().any(|r| r.0 == target)
            && (state["inventory"].as_array().is_none_or(|rows| {
                rows.iter()
                    .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(target)))
            }) || ["equipment_craft", "change_ability", "adventure_item_expiry"]
                .iter()
                .any(|name| {
                    state[*name]
                        .get(target.to_string())
                        .is_some_and(|v| !v.is_null())
                }))
        {
            return false;
        }
    }
    true
}
fn plan(
    row: &CharacterRecord,
    state: &Value,
    cat: u32,
    order: u32,
    now: i64,
) -> Result<Plan, StoreError> {
    let first = match cat {
        1 => 9,
        2 => 65,
        3 => 121,
        4 => 177,
        9 => 289,
        10 => 233,
        _ => return Ok(Plan::Reject),
    };
    if order != 0 {
        return Ok(Plan::Reject);
    }
    let end = if cat == 9 { 360 } else { first + 55 };
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .unwrap_or(0)
        .clamp(0, 3) as i32;
    let last = if cat == 9 {
        end
    } else {
        first + 31 + stage * 8
    };
    let rows = crate::tutorial_flags::inventory(state, now);
    if rows.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != rows.len() {
        return Ok(Plan::Reject);
    }
    let positions = (first..=last)
        .filter(|s| !crate::tutorial_flags::locked(state, *s))
        .collect::<Vec<_>>();
    let mut selected = rows
        .iter()
        .copied()
        .filter(|r| (first..=end).contains(&r.0) && !crate::tutorial_flags::locked(state, r.0))
        .collect::<Vec<_>>();
    selected.sort_by_key(|r| r.0);
    if cat == 1 {
        if !ordinary_gear_sort_safe(state, &rows, &selected, &positions, now) {
            return Ok(Plan::Reject);
        }
        selected.sort_by_key(|r| {
            (
                crate::ordinary_armor_catalog::sort_key(r.1).expect("validated catalog"),
                r.1,
                r.0,
            )
        });
    } else {
        selected.truncate(positions.len());
        selected.sort_by_key(|r| (r.1, r.0));
    }
    let old_map = mapping(&selected, &positions);
    let mut compact = selected.clone();
    let mut merged = false;
    if matches!(cat, 3 | 10) && !unmapped(state, false) {
        let safe = |r: Row| {
            // The pinned ordinary catalog records the actual source category
            // and cap. Trade-bound wedding materials sort by slot, but do not
            // join the ordinary material coalescing plan.
            !matches!(r.1, 10002610 | 10002617)
                && crate::plain_material_catalog::lookup(r.1)
                    .is_none_or(|entry| entry.start == first)
                && r.0 <= last
                && r.2 > 0
                && r.2 <= material_stack_capacity(r.1)
                && exact_triple(state, false, r)
                && !slot_evidence(state, r.0)
        };
        let safe_slots = selected
            .iter()
            .copied()
            .filter(|r| safe(*r))
            .map(|r| r.0)
            .collect::<BTreeSet<_>>();
        let mut candidate: Vec<Row> = Vec::new();
        for &raw in &selected {
            let mut item = raw;
            if let Some(prev) = candidate.last_mut()
                && prev.1 == item.1
                && safe_slots.contains(&prev.0)
                && safe_slots.contains(&item.0)
            {
                // Preserve the pre-existing conservative rejection for unknown
                // duplicate families. Verified ordinary material in either
                // source tab can coalesce only up to its source cap.
                if !redirect_material(item.1) {
                    return Ok(Plan::Reject);
                }
                let take = (material_stack_capacity(item.1) - prev.2).min(item.2);
                if take > 0 {
                    prev.2 += take;
                    item.2 -= take;
                    merged = true;
                }
            }
            if item.2 > 0 {
                candidate.push(item)
            }
        }
        if merged {
            let new_map = mapping(&candidate, &positions);
            if candidate.iter().any(|r| {
                let old = selected
                    .iter()
                    .find(|o| o.0 == r.0)
                    .expect("selected source");
                (old.2 != r.2 || destination(&new_map, r.0) != destination(&old_map, r.0))
                    && (slot_evidence(state, r.0)
                        || slot_evidence(state, destination(&new_map, r.0)))
            }) {
                merged = false;
            } else {
                compact = candidate;
            }
        }
    }
    let map = mapping(&compact, &positions);
    if !merged && map.iter().all(|(a, b)| a == b) {
        return Ok(Plan::NoChange);
    }
    let chosen = selected.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    let next_rows = rows
        .into_iter()
        .filter(|r| !chosen.contains(&r.0))
        .chain(
            compact
                .into_iter()
                .map(|r| (destination(&map, r.0), r.1, r.2)),
        )
        .collect::<Vec<_>>();
    let mut next = state.clone();
    if move_attrs(state, &mut next, &map, now).is_err() {
        return Ok(Plan::Reject);
    }
    next = crate::period_inventory::write_effective_inventory(&next, &next_rows, now)?;
    if move_expiry(state, &mut next, &map).is_err() {
        return Ok(Plan::Reject);
    }
    if cat == 1 {
        if crate::skill_switch_projection::relocate_sorted_bag_refs(&mut next, row, &map).is_err() {
            return Ok(Plan::Reject);
        }
        let mut actual = crate::tutorial_flags::inventory(&next, now);
        let mut expected = next_rows;
        actual.sort_unstable();
        expected.sort_unstable();
        if actual != expected {
            return Ok(Plan::Reject);
        }
    }
    Ok(Plan::Save(next, merged))
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    request: Option<(u32, u32)>,
    now: i64,
    selected_fixed_revision: Option<i64>,
) -> Result<Option<SortResult>, StoreError> {
    let reject = || {
        Some(SortResult {
            prepared: None,
            packets: vec![ack(false)],
        })
    };
    let (Some(row), Some((cat, order))) = (selected, request) else {
        return Ok(reject());
    };
    if phase != "Town" {
        return Ok(reject());
    }
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let Some(current) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return Ok(reject());
    };
    let runtime = if row.state_json == current.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    let state = runtime.state()?;
    let mut merged = false;
    let mut switch_delta = None;
    let mut unchanged = current.clone();
    let prepared = match plan(&runtime, &state, cat, order, now)? {
        Plan::Reject => return Ok(reject()),
        // The source returns the old Selected immediately for a normal
        // identity mapping and never reaches the character CAS.
        Plan::NoChange => {
            // Preserve the old Selected's source layout. Only already
            // verified fixed-material view cells may be stripped for N13.
            unchanged = match crate::selection_switch::source_selected_physical(&snapshot, &runtime)
            {
                Ok(value) => value,
                Err(StoreError::InvalidRecord) => return Ok(reject()),
                Err(e) => return Err(e),
            };
            None
        }
        Plan::Save(next, did_merge) => {
            if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
                != selected_fixed_revision
            {
                return Ok(reject());
            }
            let before =
                match crate::selection_switch::source_selected_physical(&snapshot, &runtime) {
                    Ok(value) => value,
                    Err(StoreError::InvalidRecord) => return Ok(reject()),
                    Err(e) => return Err(e),
                };
            if before.state_json != current.state_json {
                return Ok(reject());
            }
            merged = did_merge;
            let candidate =
                match crate::ordinary3_pickup::commit_candidate(&snapshot, &before, next, now) {
                    Ok(candidate) => candidate,
                    Err(StoreError::InvalidRecord) if cat == 1 => return Ok(reject()),
                    Err(err) => return Err(err),
                };
            if cat == 1 {
                if crate::inventory::main_bag_body(&snapshot, &candidate, now).is_err() {
                    return Ok(reject());
                }
                if before.state_json.contains("\"skill_switch_cn\"")
                    && before.state_json != candidate.state_json
                {
                    let growth = crate::premium_state::PremiumView::read(
                        &snapshot.globals,
                        &row.account_id,
                    )?
                    .active(22, now);
                    let prior =
                        crate::skill_switch_projection::active_switch(&before, now, growth)?;
                    let after =
                        crate::skill_switch_projection::active_switch(&candidate, now, growth)?;
                    switch_delta = crate::skill_switch_projection::change_packet(&prior, &after)?;
                }
            }
            match store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true) {
                Ok(saved) => Some(saved),
                Err(_) => return Ok(reject()),
            }
        }
    };
    let saved = prepared.as_ref().map_or(&unchanged, |s| &s.character);
    let snap = prepared.as_ref().map_or(&snapshot, |s| &s.snapshot);
    let mut packets = vec![
        packet(0, 13, crate::inventory::main_bag_body(snap, saved, now)?),
        ack(true),
    ];
    if merged {
        let row = crate::inventory::runtime_row(snap, saved, now)?;
        let catalog = crate::quests::NativeQuestCatalog::pinned()?;
        let progress = crate::quest_progress::NativeQuestProgressView::new(
            &row,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?;
        let body = progress.active561()?;
        if body.get(..4).is_some_and(|n| n != [0; 4]) {
            packets.push(packet(0, 561, body))
        }
    }
    if let Some((opcode, body)) = switch_delta {
        packets.push(packet(0, opcode, body));
    }
    Ok(Some(SortResult { prepared, packets }))
}

#[cfg(test)]
mod ordinary_gear_sort_tests {
    use super::*;
    #[test]
    fn ordinary_gear_sort_requires_exact_known_instances() {
        let rows = [(20, 20001, 1), (21, 20002, 1)];
        let positions = [9, 10];
        let original = json!({"inventory":[[20,20001,1],[21,20002,1]]});
        assert!(ordinary_gear_sort_safe(
            &original, &rows, &rows, &positions, 1800000000
        ));
        assert!(
            crate::ordinary_armor_catalog::sort_key(20002)
                < crate::ordinary_armor_catalog::sort_key(20001)
        );
        assert!(!ordinary_gear_sort_safe(
            &original,
            &rows,
            &rows,
            &positions[..1],
            1800000000
        ));
        for (key, value) in [
            ("unknown_slot_metadata", json!({"20":1})),
            ("equipment_craft", json!({"20":{"Item":20001,"Myth":1}})),
            ("adventure_item_expiry", json!({"9":[20001,1900000000]})),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            assert!(
                !ordinary_gear_sort_safe(&bad, &rows, &rows, &positions, 1800000000),
                "{key}"
            );
        }
    }
}
