//! A deliberately narrow read-only admission for the original blocked gold
//! cube alias shape. An unmerged role's fixed assets are never pooled, moved,
//! granted, or spent by this native compatibility path.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde_json::Value;
use std::collections::BTreeSet;

const BLOCK: &str = "legacy or misplaced fixed material";
const META: [&str; 8] = [
    "equipment_lock",
    "inventory_locks",
    "sort_lock",
    "unsealed",
    "durability",
    "equipment_craft",
    "change_ability",
    "adventure_item_expiry",
];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn entry<'a>(globals: &'a Value, field: &str, owner: &str) -> Option<&'a Value> {
    globals.get(field).and_then(|v| v.get(owner))
}
pub(crate) fn blocked(globals: &Value, owner: &str) -> bool {
    entry(globals, "AccountFixedMaterialBlocks", owner).is_some()
}
fn fixed_index(item: i64) -> Option<i64> {
    SharedMaterialKind::ALL
        .iter()
        .position(|kind| i64::from(kind.item()) == item)
        .map(|n| n as i64)
}
fn fixed_slot(slot: i64) -> bool {
    (363..=374).contains(&slot)
}
fn alias(item: i64, slot: i64) -> bool {
    item == 3262 && (121..=176).contains(&slot)
}
fn numeric_key(key: &str) -> Option<i64> {
    if key.is_empty() || !key.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}
fn raw_fixed(item: &Value, cargo: bool) -> bool {
    item.as_array().is_some_and(|a| {
        (!cargo && a.first().and_then(Value::as_i64).is_some_and(fixed_slot))
            || a.get(1)
                .and_then(Value::as_i64)
                .and_then(fixed_index)
                .is_some()
    })
}
fn row_inventory(state: &Value, field: &str) -> Option<Vec<String>> {
    match state.get(field) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(rows)) => {
            let mut picked = rows
                .iter()
                .filter(|item| raw_fixed(item, field != "inventory"))
                .map(Value::to_string)
                .collect::<Vec<_>>();
            // Original WithInventory sorts by numerical slot. Preserve the
            // actual instance, quantity and attributes, not an accidental
            // insertion order from a pre-migration archive.
            picked.sort();
            Some(picked)
        }
        Some(_) => None,
    }
}
fn row_fixed_positions(state: &Value) -> BTreeSet<i64> {
    let mut slots: BTreeSet<i64> = (363..=374).collect();
    for (field, offset) in [("inventory", 0i64), ("personal_cargo_items", 131072)] {
        for item in state
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if raw_fixed(item, field != "inventory")
                && let Some(slot) = item
                    .get(0)
                    .and_then(Value::as_i64)
                    .and_then(|n| n.checked_add(offset))
            {
                slots.insert(slot);
            }
        }
    }
    slots
}
fn raw_at(state: &Value, field: &str, slots: &BTreeSet<i64>) -> Option<String> {
    match state.get(field) {
        None | Some(Value::Null) => None,
        Some(Value::Object(map)) => {
            let mut selected = map
                .iter()
                .filter(|(key, _)| numeric_key(key).is_some_and(|slot| slots.contains(&slot)))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Vec<_>>();
            selected.sort_by(|(a, _), (b, _)| a.cmp(b));
            if selected.is_empty() {
                None
            } else {
                Some(serde_json::to_string(&selected).expect("JSON values"))
            }
        }
        Some(value) => Some(value.to_string()),
    }
}
fn preserve_row_state(before: &Value, next: &Value) -> Result<(), StoreError> {
    for name in ["inventory", "personal_cargo_items"] {
        match (row_inventory(before, name), row_inventory(next, name)) {
            (Some(old), Some(new)) if old == new => {}
            (None, None) if before.get(name) == next.get(name) => {}
            _ => return Err(invalid()),
        }
    }
    let slots = row_fixed_positions(before)
        .union(&row_fixed_positions(next))
        .copied()
        .collect::<BTreeSet<_>>();
    for name in META {
        if raw_at(before, name, &slots) != raw_at(next, name, &slots) {
            return Err(invalid());
        }
    }
    Ok(())
}
pub(crate) fn preserve_row(
    globals: &Value,
    before: &CharacterRecord,
    next: &CharacterRecord,
) -> Result<(), StoreError> {
    if blocked(globals, &before.account_id) {
        if before.id != next.id || before.account_id != next.account_id {
            return Err(invalid());
        }
        preserve_row_state(&before.state()?, &next.state()?)?;
    }
    Ok(())
}
// Account cargo may store a historical fixed material in its own numbered
// list. Never change those instances or their slot metadata as a side effect.
fn cargo_view(raw: Option<&Value>) -> Result<Value, StoreError> {
    let Some(raw) = raw else {
        return Ok(serde_json::json!({}));
    };
    let root: Value =
        serde_json::from_str(raw.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
    if !root.is_object() {
        return Err(invalid());
    }
    if let Some(items) = root.get("Items").filter(|v| !v.is_null()) {
        let rows = items.as_array().ok_or_else(invalid)?;
        if rows.iter().any(|v| {
            !v.as_array()
                .is_some_and(|row| row.len() == 3 && row.iter().all(|n| n.as_i64().is_some()))
        }) {
            return Err(invalid());
        }
    }
    let mut state = serde_json::json!({"personal_cargo_items":root["Items"].clone()});
    if let Some(attrs) = root.get("Attributes").filter(|v| !v.is_null()) {
        let attrs = attrs.as_object().ok_or_else(invalid)?;
        for name in META {
            if let Some(value) = attrs.get(name) {
                state[name] = value.clone();
            }
        }
    }
    Ok(state)
}
pub(crate) fn preserve_globals(before: &Value, next: &Value) -> Result<(), StoreError> {
    let old = before.get("AccountFixedMaterialBlocks");
    let new = next.get("AccountFixedMaterialBlocks");
    if old.map(Value::to_string) != new.map(Value::to_string) {
        return Err(invalid());
    }
    if let Some(blocks) = old.and_then(Value::as_object) {
        for owner in blocks.keys() {
            let a = entry(before, "AccountFixedMaterials", owner);
            let b = entry(next, "AccountFixedMaterials", owner);
            if a.map(Value::to_string) != b.map(Value::to_string) {
                return Err(invalid());
            }
            let a = entry(before, "AccountCargoItems", owner);
            let b = entry(next, "AccountCargoItems", owner);
            if a != b {
                let old = cargo_view(a)?;
                let new = cargo_view(b)?;
                preserve_row_state(&old, &new)?;
            }
        }
    }
    Ok(())
}
/// Verify every durable role of this owner, not merely the selected role. The
/// exact source alias is the only exception to canonical slot positions. A
/// malformed/unknown reason, an existing conflicting pool, duplicate slots,
/// fixed metadata, another alias, or a non-gold misplaced item stays refused.
pub(crate) fn eligible(snapshot: &NativeAccountSnapshot, owner: &str) -> Result<bool, StoreError> {
    if snapshot.account.id != owner
        || entry(&snapshot.globals, "AccountFixedMaterialBlocks", owner).and_then(Value::as_str)
            != Some(BLOCK)
        || entry(&snapshot.globals, "AccountFixedMaterials", owner).is_some()
    {
        return Ok(false);
    }
    let mut aliases = 0;
    let mut canonical_gold = false;
    let mut totals = [0i64; 12];
    for row in &snapshot.characters {
        if row.account_id != owner {
            return Ok(false);
        }
        let state = row.state()?;
        if crate::inventory::validate_fixed_slot_metadata(&state).is_err() {
            return Ok(false);
        }
        let rows = match state.get("inventory") {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(rows)) => rows.as_slice(),
            _ => return Ok(false),
        };
        let mut slots = BTreeSet::new();
        for raw in rows {
            let Some(cells) = raw.as_array().filter(|cells| cells.len() == 3) else {
                return Ok(false);
            };
            let (Some(slot), Some(item), Some(count)) =
                (cells[0].as_i64(), cells[1].as_i64(), cells[2].as_i64())
            else {
                return Ok(false);
            };
            if !slots.insert(slot) {
                return Ok(false);
            }
            if !raw_fixed(raw, false) {
                continue;
            }
            let Some(index) = fixed_index(item) else {
                return Ok(false);
            };
            if !(1..=i64::from(i32::MAX)).contains(&count) {
                return Ok(false);
            }
            totals[index as usize] = totals[index as usize]
                .checked_add(count)
                .ok_or_else(invalid)?;
            if totals[index as usize] > i64::from(i32::MAX) {
                return Ok(false);
            }
            if item == 3262 && slot == 368 {
                canonical_gold = true;
            }
            if slot != 363 + index {
                if !alias(item, slot)
                    || slot > i64::from(152 + crate::tutorial_flags::expansion(&state))
                {
                    return Ok(false);
                }
                aliases += 1;
                let positions = BTreeSet::from([slot]);
                if META
                    .iter()
                    .any(|name| raw_at(&state, name, &positions).is_some())
                {
                    return Ok(false);
                }
            }
        }
    }
    Ok(aliases == 1 && !canonical_gold)
}
/// Runtime readers can expose the original isolated view, but never a staged
/// row whose fixed assets already differ from the cached durable baseline.
pub(crate) fn eligible_row(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<bool, StoreError> {
    if !eligible(snapshot, &row.account_id)? {
        return Ok(false);
    }
    let old = snapshot
        .characters
        .iter()
        .find(|old| old.id == row.id && old.account_id == row.account_id)
        .ok_or_else(invalid)?;
    preserve_row(&snapshot.globals, old, row)?;
    Ok(true)
}
