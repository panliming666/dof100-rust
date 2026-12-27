//! Original personal-cargo views, preserving stored rows and canonical attributes.
use crate::{
    craft::NativeCraftView,
    repair_catalog::max_durability,
    store::{CharacterRecord, StoreError},
};
use dof100_wire::InventoryRow153;
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// The source catches malformed/non-int stages, then clamps a valid int to 0..16.
pub fn cargo_capacity(state: &Value) -> u16 {
    let stage = state
        .get("personal_cargo_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 16);
    (8 + stage * 16) as u16
}

/// Read the original triples. Capacity, uniqueness and positive amounts are move
/// preconditions, not read-time filters for a legacy cargo snapshot.
pub fn rows(state: &Value, now: i64) -> Result<Vec<(i32, i64, i64)>, StoreError> {
    let Some(items) = state.get("personal_cargo_items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in items {
        let cells = item
            .as_array()
            .filter(|v| v.len() >= 3)
            .ok_or_else(invalid)?;
        let slot = cells[0]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        let item = cells[1].as_i64().ok_or_else(invalid)?;
        if !crate::period_inventory::visible(state, slot, item, true, now) {
            continue;
        }
        let count = cells[2].as_i64().ok_or_else(invalid)?;
        out.push((slot, item, count));
    }
    Ok(out)
}

// GetUnsealed/GetDurability parse their complete maps before selecting cargo
// keys. A malformed numeric value returns the already collected dictionary.
fn integer(value: &Value) -> Result<Option<i32>, ()> {
    if !value.is_number() {
        return Ok(None);
    }
    value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .map(Some)
        .ok_or(())
}
fn bytes(record: &Value, name: &str, count: usize) -> Result<Option<Vec<u8>>, ()> {
    let Some(values) = record.get(name).and_then(Value::as_array) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for value in values {
        let Some(value) = integer(value)? else {
            return Ok(None);
        };
        out.push(value as u8);
    }
    Ok((out.len() == count).then_some(out))
}
struct Seal {
    count: u8,
    fields: [Vec<u8>; 3],
}
fn seal_at(state: &Value, key: i32) -> Option<Seal> {
    let map = state.get("unsealed")?.as_object()?;
    let mut found = None;
    'records: for (raw, record) in map {
        let Ok(slot) = raw.trim().parse::<i32>() else {
            continue;
        };
        if !record.is_object() {
            continue;
        }
        let count = match record.get("count").map(integer).transpose() {
            Ok(v) => v.flatten().unwrap_or(0),
            Err(()) => break,
        };
        if !(1..=3).contains(&count) {
            continue;
        }
        let mut fields = [Vec::new(), Vec::new(), Vec::new()];
        let mut valid = true;
        for (at, name) in ["ids", "w1", "w2"].into_iter().enumerate() {
            match bytes(record, name, count as usize) {
                Ok(Some(value)) => fields[at] = value,
                Ok(None) => valid = false,
                Err(()) => return found,
            }
        }
        if !valid {
            continue 'records;
        }
        if slot == key {
            found = Some(Seal {
                count: count as u8,
                fields,
            });
        }
    }
    found
}
pub(crate) fn durability_at(state: &Value, key: i32) -> Option<i32> {
    let map = state.get("durability")?.as_object()?;
    let mut found = None;
    for (raw, value) in map {
        let Ok(slot) = raw.trim().parse::<i32>() else {
            continue;
        };
        match integer(value) {
            Ok(Some(v)) if v >= 0 && slot == key => found = Some(v),
            Err(()) => break,
            _ => {}
        }
    }
    found
}
pub(crate) fn apply_slot_seal(attributes: &mut [u8; 143], state: &Value, key: i32) -> bool {
    let Some(seal) = seal_at(state, key) else {
        return false;
    };
    attributes[61] = seal.count;
    attributes[72] = 255;
    for (field, values) in seal.fields.iter().enumerate() {
        attributes[62 + field * 3..62 + field * 3 + values.len()].copy_from_slice(values);
    }
    true
}

/// One UpdateItem14 core with the original cargo attribute remapping and craft.
pub fn core_row(state: &Value, slot: i32, item: i64, count: i64) -> Result<[u8; 153], StoreError> {
    let canonical = 131072i32.wrapping_add(slot);
    let mut attributes = [0; 143];
    if (0..=65535).contains(&slot) {
        apply_slot_seal(&mut attributes, state, canonical);
    }
    if item > 0 {
        let maximum = max_durability(item as u32)?;
        if maximum > 0 {
            let current = if (0..=65535).contains(&slot) {
                durability_at(state, canonical)
            } else {
                None
            }
            .unwrap_or(i32::from(maximum))
            .min(i32::from(maximum)) as u16;
            attributes[1..3].copy_from_slice(&current.to_le_bytes());
        }
    }
    let mut core = InventoryRow153 {
        slot: slot.clamp(0, 65535) as u16,
        template: item.clamp(0, i64::from(u32::MAX)) as u32,
        quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
        attributes,
    }
    .encode();
    NativeCraftView::read(state)?.apply_core(&mut core, canonical)?;
    Ok(core)
}

pub fn personal_cargo_body(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut items = rows(&state, now)?;
    items.sort_by_key(|i| i.0);
    let mut body = vec![2];
    body.extend(cargo_capacity(&state).to_le_bytes());
    body.extend((items.len() as u16).to_le_bytes());
    for (slot, item, count) in items {
        body.extend(core_row(&state, slot, item, count)?);
    }
    body.push(0);
    Ok(body)
}
