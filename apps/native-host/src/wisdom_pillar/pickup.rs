//! Fixed Wisdom pool rules and the original one-time new-copy mythology hook.
//! This writer alone is not an authorized ground pickup or a saved receipt.
use super::{DUNGEON, invalid};
use crate::{
    craft::CraftState,
    ordinary3_combat::{DrawKind, LootRandom},
    store::{CharacterRecord, StoreError},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub fn metadata() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Value = serde_json::from_slice(include_bytes!(
            "../../resources/native-entry/wisdom-pickup-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if value["Schema"] != 1
            || value["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || value["Dungeon"] != DUNGEON
            || value["Items"].as_array().is_none_or(|r| r.len() != 246)
            || value["Myth"].as_array().is_none_or(|r| r.len() != 35)
        {
            return Err(invalid());
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn pools(item: i64) -> Result<&'static Vec<Value>, StoreError> {
    let row = metadata()?["Myth"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|r| r["Item"].as_i64() == Some(item))
        .ok_or_else(invalid)?;
    let rows = row["Pools"].as_array().ok_or_else(invalid)?;
    if !(1..=5).contains(&rows.len()) || rows.iter().any(|r| r.as_array().is_none_or(Vec::is_empty))
    {
        return Err(invalid());
    }
    Ok(rows)
}
pub fn myth_options(item: i64, random: &mut impl LootRandom) -> Result<String, StoreError> {
    let mut bytes = [0u8; 5];
    for (i, pool) in pools(item)?.iter().enumerate() {
        let pool = pool.as_array().ok_or_else(invalid)?;
        let index = random.draw(DrawKind::NextMax, 0, pool.len() as i64)?;
        let value = usize::try_from(index)
            .ok()
            .and_then(|n| pool.get(n))
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(invalid)?;
        bytes[i] = value;
    }
    Ok(bytes.iter().map(|b| format!("{b:02X}")).collect())
}
pub fn valid_options(item: i64, text: &str) -> Result<bool, StoreError> {
    if text.len() != 10
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    {
        return Ok(false);
    }
    let mut bytes = [0u8; 5];
    for (i, part) in text.as_bytes().chunks_exact(2).enumerate() {
        bytes[i] = u8::from_str_radix(std::str::from_utf8(part).map_err(|_| invalid())?, 16)
            .map_err(|_| invalid())?;
    }
    let rows = pools(item)?;
    for (i, value) in bytes.iter().enumerate() {
        if let Some(pool) = rows.get(i) {
            if !pool
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .any(|v| v.as_u64() == Some(u64::from(*value)))
            {
                return Ok(false);
            }
        } else if *value != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
/// `options` is trusted original-observation/system entropy, never client data.
/// Retained slot/item copies never invoke it, even when their old craft is odd.
pub fn write_received(
    row: &CharacterRecord,
    next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
    mut options: impl FnMut(i64) -> Result<String, StoreError>,
) -> Result<Option<CharacterRecord>, StoreError> {
    let rules = metadata()?["Items"].as_array().ok_or_else(invalid)?;
    let rule = |item| rules.iter().find(|r| r["Item"].as_i64() == Some(item));
    let written = crate::tutorial_flags::write_received_items_with_craft(
        row,
        next,
        items,
        now,
        |item| {
            rule(item)
                .and_then(|r| r["Durability"].as_u64())
                .and_then(|n| u16::try_from(n).ok())
        },
        |state, slot, item, count| {
            if !(9..=64).contains(&slot) || rule(item).is_none_or(|r| r["Rarity"] != 7) {
                return Ok(true);
            }
            if count != 1 || !(1..=i64::from(u32::MAX)).contains(&item) {
                return Ok(false);
            }
            let myth = options(item)?;
            if !valid_options(item, &myth)? {
                return Err(invalid());
            }
            if state.get("equipment_craft").is_none_or(Value::is_null) {
                state["equipment_craft"] = json!({});
            }
            let Some(records) = state["equipment_craft"].as_object_mut() else {
                return Ok(false);
            };
            records.insert(
                slot.to_string(),
                serde_json::to_value(CraftState {
                    item,
                    myth,
                    ..Default::default()
                })
                .map_err(|_| invalid())?,
            );
            Ok(true)
        },
    )?;
    written
        .map(|mut written| {
            written.state_json = crate::source_state_json::state(&written.state()?)?;
            Ok(written)
        })
        .transpose()
}
