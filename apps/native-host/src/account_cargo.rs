//! Account-owned cargo snapshots and their original read-only character view.
use crate::{
    personal_cargo::{core_row, rows},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde_json::{Value, json};

const ATTRIBUTES: [&str; 5] = [
    "unsealed",
    "durability",
    "equipment_craft",
    "change_ability",
    "adventure_item_expiry",
];
const STAMPS: [&str; 6] = [
    "spirit_stone_cargo_week",
    "raid_ticket_cargo_week",
    "pc_room_cargo_day",
    "special_item_cargo_week",
    "monday_shop_cargo_week",
    "cash_item_cargo_month",
];

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn owner_value<'a>(
    globals: &'a Value,
    field: &str,
    account: &str,
) -> Result<Option<&'a Value>, StoreError> {
    let globals = globals.as_object().ok_or_else(invalid)?;
    match globals.get(field) {
        None => Ok(None),
        Some(values) => Ok(values.as_object().ok_or_else(invalid)?.get(account)),
    }
}

/// FileDb's account record is JSON text. Its independent capacity dictionary
/// always overrides any old Capacity member inside that text.
pub fn account_snapshot(globals: &Value, account: &str) -> Result<Value, StoreError> {
    let saved = owner_value(globals, "AccountCargoItems", account)?;
    let mut root: Value = match saved {
        Some(value) => {
            serde_json::from_str(value.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?
        }
        None => json!({}),
    };
    let capacity = owner_value(globals, "AccountCargoCapacity", account)?
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let map = root.as_object_mut().ok_or_else(invalid)?;
    map.insert("Capacity".to_owned(), json!(capacity));
    for (name, fallback) in [("Items", json!([])), ("Gold", json!(0))] {
        if map.get(name).is_none_or(Value::is_null) {
            map.insert(name.to_owned(), fallback);
        }
    }
    Ok(root)
}

fn cargo_key(key: &str) -> bool {
    // NumberStyles.Integer accepts these leading/trailing ASCII spaces and
    // an optional sign; retain the original property name when copying it.
    key.trim_matches([' ', '\t', '\n', '\r', '\u{000b}', '\u{000c}'])
        .parse::<i32>()
        .is_ok_and(|n| (131072..196608).contains(&n))
}

/// Replacing the virtual cargo never changes the owner's real personal cargo,
/// ordinary inventory, worn attributes, or any account's persistent record.
pub fn virtual_row(
    owner: &CharacterRecord,
    snapshot: &Value,
) -> Result<CharacterRecord, StoreError> {
    let snapshot = snapshot.as_object().ok_or_else(invalid)?;
    let mut state = owner.state()?;
    let root = state.as_object_mut().ok_or_else(invalid)?;
    root.insert(
        "personal_cargo_items".to_owned(),
        snapshot
            .get("Items")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!([])),
    );
    for key in STAMPS {
        if let Some(value) = snapshot
            .get(key)
            .filter(|v| !v.is_null() && !v.is_array() && !v.is_object())
        {
            root.insert(key.to_owned(), value.clone());
        } else {
            root.remove(key);
        }
    }
    let saved = snapshot.get("Attributes").and_then(Value::as_object);
    for key in ATTRIBUTES {
        let mut attributes = root
            .get(key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        attributes.retain(|key, _| !cargo_key(key));
        if let Some(values) = saved.and_then(|v| v.get(key)).and_then(Value::as_object) {
            for (name, value) in values.iter().filter(|(name, _)| cargo_key(name)) {
                attributes.insert(name.clone(), value.clone());
            }
        }
        root.insert(key.to_owned(), Value::Object(attributes));
    }
    let mut row = owner.clone();
    row.state_json = state.to_string();
    Ok(row)
}

/// Original container12: capacity, independent account gold, then core rows.
/// This packet has no personal-cargo trailing byte.
pub fn snapshot_body(
    owner: &CharacterRecord,
    snapshot: &Value,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let capacity = snapshot
        .get("Capacity")
        .filter(|v| !v.is_null())
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let gold = snapshot
        .get("Gold")
        .filter(|v| !v.is_null())
        .map_or(Some(0), Value::as_i64)
        .ok_or_else(invalid)?;
    let row = virtual_row(owner, snapshot)?;
    let state = row.state()?;
    let mut items = rows(&state, now)?;
    items.sort_by_key(|i| i.0);
    let mut body = vec![12];
    body.extend((capacity as u16).to_le_bytes());
    body.extend((gold as u32).to_le_bytes());
    body.extend((items.len() as u16).to_le_bytes());
    for (slot, item, count) in items {
        body.extend(core_row(&state, slot, item, count)?);
    }
    Ok(body)
}

pub fn account_cargo_body(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    if owner.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let cargo = account_snapshot(&snapshot.globals, &snapshot.account.id)?;
    snapshot_body(owner, &cargo, now)
}

/// The fields participating in the original virtual cargo attribute mapping.
pub fn attribute_fields() -> &'static [&'static str] {
    &ATTRIBUTES
}

/// The independent period receipts copied from the shared cargo snapshot.
pub fn stamp_fields() -> &'static [&'static str] {
    &STAMPS
}
