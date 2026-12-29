//! C20 main bag, existing non-equipment categories and the exact ordinary
//! bare-title equipment-tab slice. No account-cargo or talisman routing.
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
// Category 1 remains closed for every other equipment family. This is
// only the fixed-source already-held bare title, with strictly writable
// original rows, original opened cells, and no inventory/skill attributes.
fn plan_title_equipment(state: &Value, order: u32, now: i64) -> Result<Plan, StoreError> {
    if order != 0 {
        return Ok(Plan::Reject);
    }
    let stage = match state.get("inventory_expansion_stage") {
        None => 0,
        Some(value) => match value.as_i64().filter(|n| (0..=3).contains(n)) {
            Some(n) => n as i32,
            None => return Ok(Plan::Reject),
        },
    };
    let last = 40 + stage * 8;
    let Some(raw) = state.get("inventory").and_then(Value::as_array) else {
        return Ok(Plan::Reject);
    };
    let Ok(mut strict) = crate::inventory::rows(state) else {
        return Ok(Plan::Reject);
    };
    let mut rows = crate::tutorial_flags::inventory(state, now);
    strict.sort_unstable();
    rows.sort_unstable();
    if raw.len() != strict.len()
        || rows != strict
        || rows.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != rows.len()
        || rows.iter().any(|r| !exact_triple(state, false, *r))
    {
        return Ok(Plan::Reject);
    }
    let is_title = crate::main_bag_moves::bare_title;
    if rows.iter().any(|r| {
        ((9..=64).contains(&r.0) && (!is_title(r.1) || r.0 > last))
            || (is_title(r.1)
                && (r.2 != 1
                    || !((3..=8).contains(&r.0) || (9..=last).contains(&r.0))
                    || crate::period_inventory::classify(r.1) != 0))
    }) || !rows
        .iter()
        .any(|r| (9..=last).contains(&r.0) && is_title(r.1))
    {
        return Ok(Plan::Reject);
    }
    let positions = (9..=last)
        .filter(|s| !crate::tutorial_flags::locked(state, *s))
        .collect::<Vec<_>>();
    let mut selected = rows
        .iter()
        .copied()
        .filter(|r| (9..=last).contains(&r.0) && !crate::tutorial_flags::locked(state, r.0))
        .collect::<Vec<_>>();
    if selected.len() > positions.len() {
        return Ok(Plan::Reject);
    }
    // The original WornSlot, level, rarity and ItemId are identical for
    // every admitted individual title, so only the stable old slot remains.
    selected.sort_by_key(|r| r.0);
    let map = mapping(&selected, &positions);
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return Ok(Plan::Reject);
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if let Some(value) = state.get(name).filter(|v| !v.is_null()) {
            let Some(values) = value.as_object() else {
                return Ok(Plan::Reject);
            };
            if values.keys().any(|key| {
                key.parse::<i32>()
                    .ok()
                    .is_none_or(|n| n < 0 || n.to_string() != *key)
            }) {
                return Ok(Plan::Reject);
            }
        }
        root.shift_remove(name);
    }
    let mut keys = rows
        .iter()
        .filter(|r| is_title(r.1))
        .map(|r| r.0)
        .collect::<Vec<_>>();
    keys.extend(map.iter().map(|(_, to)| *to));
    if !crate::main_bag_moves::bare_title_positions_clean(&neutral, &keys)
        || map.iter().any(|&(from, to)| {
            crate::tutorial_flags::locked(state, from) || crate::tutorial_flags::locked(state, to)
        })
    {
        return Ok(Plan::Reject);
    }
    if map.iter().all(|(from, to)| from == to) {
        return Ok(Plan::NoChange);
    }
    // Never change or coalesce a title, and never sort the quickbar or
    // an unrelated ordinary tab. Only the selected unlocked source keys
    // are allowed to change, via the existing original attribute planner.
    let mut expected = rows
        .iter()
        .map(|r| {
            map.iter()
                .find(|(from, _)| *from == r.0)
                .map_or(*r, |(_, to)| (*to, r.1, r.2))
        })
        .collect::<Vec<_>>();
    if expected.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != expected.len() {
        return Ok(Plan::Reject);
    }
    let mut next = state.clone();
    if move_attrs(state, &mut next, &map, now).is_err() {
        return Ok(Plan::Reject);
    }
    next = crate::period_inventory::write_effective_inventory(&next, &expected, now)?;
    if move_expiry(state, &mut next, &map).is_err()
        || !crate::main_bag_moves::bare_title_unchanged(state, &next, &keys, &[])
    {
        return Ok(Plan::Reject);
    }
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    let Ok(mut actual_strict) = crate::inventory::rows(&next) else {
        return Ok(Plan::Reject);
    };
    expected.sort_unstable();
    actual.sort_unstable();
    actual_strict.sort_unstable();
    if actual != expected || actual_strict != expected {
        return Ok(Plan::Reject);
    }
    Ok(Plan::Save(next, false))
}
fn plan(state: &Value, cat: u32, order: u32, now: i64) -> Result<Plan, StoreError> {
    if cat == 1 {
        return plan_title_equipment(state, order, now);
    }
    let first = match cat {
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
    selected.truncate(positions.len());
    selected.sort_by_key(|r| (r.1, r.0));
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
    // The newly admitted equipment-tab branch requires the exact actual
    // selected character and current fixed-view revision, including its
    // no-op read. Never reuse a candidate or stale selected row as authority.
    if cat == 1 {
        if row.account_id != snapshot.account.id
            || current.account_id != snapshot.account.id
            || snapshot
                .characters
                .iter()
                .filter(|r| r.id == row.id)
                .count()
                != 1
            || snapshot
                .globals
                .get("AccountFixedMaterialBlocks")
                .and_then(|v| v.get(&row.account_id))
                .is_some()
            || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
                != selected_fixed_revision
        {
            return Ok(reject());
        }
        let selected_physical =
            match crate::selection_switch::source_selected_physical(&snapshot, row) {
                Ok(value) => value,
                Err(StoreError::InvalidRecord) => return Ok(reject()),
                Err(e) => return Err(e),
            };
        if selected_physical != *current {
            return Ok(reject());
        }
    }
    let runtime = if row.state_json == current.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    let state = runtime.state()?;
    let mut merged = false;
    let mut unchanged = current.clone();
    let prepared = match plan(&state, cat, order, now)? {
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
            let mut candidate =
                crate::ordinary3_pickup::commit_candidate(&snapshot, &before, next, now)?;
            // WithInventory/CommitCharacterState persist the default Source
            // JsonNode encoding, including retained legacy lock-map aliases.
            candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
            // The narrow title branch still passes the original strict bag
            // serialization preflight, never a permissive legacy reader.
            if cat == 1 && crate::inventory::main_bag_body(&snapshot, &candidate, now).is_err() {
                return Ok(reject());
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
    Ok(Some(SortResult { prepared, packets }))
}

#[cfg(test)]
mod bare_title_main_sort_tests {
    use super::*;

    fn ordinary_title_fixture() -> Value {
        let title = 400330062i64;
        json!({"inventory":[[18,title,1],[16,title,1],[12,title,1],[3,title,1],[65,1107,2]],
            "inventory_expansion_stage":0,"inventory_locks":{"12":true},
            "personal_cargo_items":[[7,1107,1]],"gold":7,"cera":0})
    }

    #[test]
    fn source_bare_title_equipment_sort_keeps_lock_quick_and_individual_rows() {
        let title = 400330062i64;
        let state = ordinary_title_fixture();
        let previous = state.clone();
        let now = 1_800_000_000;
        let Plan::Save(sorted, merged) = plan(&state, 1, 0, now).unwrap() else {
            panic!("original title-only equipment tab sort");
        };
        assert!(!merged);
        assert_eq!(
            sorted["inventory"],
            json!([
                [3, title, 1],
                [9, title, 1],
                [10, title, 1],
                [12, title, 1],
                [65, 1107, 2]
            ])
        );
        let mut before = state.clone();
        let mut after = sorted.clone();
        before.as_object_mut().unwrap().shift_remove("inventory");
        after.as_object_mut().unwrap().shift_remove("inventory");
        assert_eq!(before, after);
        assert_eq!(state, previous);
        assert!(matches!(plan(&sorted, 1, 0, now).unwrap(), Plan::NoChange));
        assert!(matches!(plan(&state, 1, 1, now).unwrap(), Plan::Reject));
    }

    #[test]
    fn bare_title_equipment_sort_rejects_other_gear_and_legacy_or_unverified_state() {
        let title = 400330062i64;
        let state = ordinary_title_fixture();
        let now = 1_800_000_000;
        for (key, value) in [
            (
                "inventory",
                json!([[16, 14000, 1], [18, title, 1], [65, 1107, 2]]),
            ),
            ("inventory", json!([[16, 400360007, 1], [18, title, 1]])),
            ("inventory", json!([[16, title, 1], [41, title, 1]])),
            ("inventory", json!([[16, title, 2], [18, title, 1]])),
            ("inventory", json!([[16, title, 1], [16, title, 1]])),
            (
                "inventory",
                json!([[16, title, 1, "legacy"], [18, title, 1]]),
            ),
            ("inventory", json!([[16, title, 1], [18, title, 1.5]])),
            ("inventory", json!([[16, title, 1], [65, title, 1]])),
            ("inventory", json!([[65, 1107, 2]])),
            ("inventory_expansion_stage", json!(4)),
            ("inventory_expansion_stage", json!(1.5)),
            ("inventory_locks", json!({" +12\0":true})),
            ("durability", json!({"16":0})),
            ("change_ability", json!({"9":[title,1]})),
            ("adventure_item_expiry", json!({"18":[title,now+60]})),
            ("skill_switch_cn", json!({})),
            ("unknown_slot_metadata", json!({"16":1})),
        ] {
            let mut blocked = state.clone();
            blocked[key] = value;
            let unchanged = blocked.clone();
            assert!(matches!(plan(&blocked, 1, 0, now).unwrap(), Plan::Reject));
            assert_eq!(blocked, unchanged);
        }
    }
}
