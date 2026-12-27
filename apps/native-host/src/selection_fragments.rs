//! Original TownBurst transfer of accessible legacy compass fragments.
use crate::{
    adventure_account::{account_challenges, normalized_account},
    period_inventory::{effective_inventory, write_effective_inventory},
    selection_story_hunt::physical,
    selection_switch::{commit_projection, commit_view},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    tutorial_flags::{expansion, locked},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const FIRST: i64 = 490017334;
const FIELDS: [&str; 4] = ["CompassA", "CompassS", "CompassSS", "CompassSSS"];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub struct FragmentCollectionPlan {
    pub character: CharacterRecord,
    pub globals: Value,
    pub attempted: bool,
}
fn unchanged(snapshot: &NativeAccountSnapshot, row: &CharacterRecord) -> FragmentCollectionPlan {
    FragmentCollectionPlan {
        character: row.clone(),
        globals: snapshot.globals.clone(),
        attempted: false,
    }
}
fn number(value: &Value, key: &str) -> Result<i32, StoreError> {
    value
        .get(key)
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)
}
fn ulong(value: Option<&Value>, key: &str) -> Result<u64, StoreError> {
    value
        .and_then(|v| v.get(key))
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(invalid)
}
fn projected(snapshot: &NativeAccountSnapshot, owner: &str) -> bool {
    snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(owner))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|v| v.as_i64().is_some_and(|v| v > 0)))
}
/// Only needed when WithInventory rolled back without changing any JSON value.
/// Whitespace proves source normalization changes bytes; plain compact ASCII
/// is unchanged. Ambiguous legacy encoder forms stay outside this admission.
fn normalized_bytes_differ(raw: &str) -> Result<bool, StoreError> {
    let mut quoted = false;
    let mut escaped = false;
    let mut safe = true;
    let mut whitespace = false;
    for byte in raw.bytes() {
        if quoted {
            if escaped {
                safe = false;
                escaped = false;
            } else if byte == b'\\' {
                safe = false;
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            } else if !(byte.is_ascii_alphanumeric()
                || matches!(byte, b' ' | b'_' | b'-' | b'.' | b':' | b'/'))
            {
                safe = false;
            }
        } else if byte == b'"' {
            quoted = true;
        } else if byte.is_ascii_whitespace() {
            whitespace = true;
        }
    }
    if whitespace {
        return Ok(true);
    }
    if safe {
        return Ok(false);
    }
    Err(invalid())
}
/// This world candidate is saved with the character as one original
/// CommitTeamAndCharacter. Refused counts/locks/removals publish neither part.
pub fn collect_legacy_fragments(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<FragmentCollectionPlan, StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let view = commit_view(snapshot, row)?;
    let inventory = effective_inventory(&view, now);
    if !inventory.iter().any(|i| (FIRST..FIRST + 4).contains(&i.1)) {
        return Ok(unchanged(snapshot, row));
    }
    let book = snapshot.globals.get("AdventureAccounts");
    if book.is_some_and(|v| !v.is_object()) {
        return Err(invalid());
    }
    let previous = book
        .and_then(|v| v.get(&row.account_id))
        .filter(|v| !v.is_null());
    let mut account = normalized_account(previous, now)?;
    let mut lines = Vec::new();
    let extra = expansion(&view);
    for &(slot, item, count) in &inventory {
        if !(FIRST..FIRST + 4).contains(&item)
            || locked(&view, slot)
            || !((121..=152 + extra).contains(&slot)
                || (3..=8).contains(&slot)
                || (65..=96 + extra).contains(&slot))
        {
            continue;
        }
        if count > i64::from(i32::MAX) {
            return Ok(unchanged(snapshot, row));
        }
        let key = FIELDS[(item - FIRST) as usize];
        let before = number(&account["Materials"], key)?;
        let after = i64::from(before) + count;
        if before < 0 || after > i64::from(i32::MAX) {
            return Ok(unchanged(snapshot, row));
        }
        account["Materials"][key] = json!(after);
        lines.push((slot, item, count));
    }
    if lines.is_empty() {
        return Ok(unchanged(snapshot, row));
    }
    let mut seen = BTreeSet::new();
    let mut cleared = view.clone();
    for &(slot, item, count) in &lines {
        if !(3..=65535).contains(&slot)
            || !seen.insert(slot)
            || locked(&view, slot)
            || inventory.iter().filter(|i| i.0 == slot).count() != 1
            || !inventory
                .iter()
                .any(|i| i.0 == slot && i.1 == item && i.2 >= count)
        {
            return Ok(unchanged(snapshot, row));
        }
        for field in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            if let Some(value) = cleared.get_mut(field).filter(|v| !v.is_null()) {
                let Some(map) = value.as_object_mut() else {
                    return Ok(unchanged(snapshot, row));
                };
                let key = slot.to_string();
                if map.get(&key).is_some_and(|v| !v.is_null()) {
                    map.remove(&key);
                }
            }
        }
    }
    let remaining = inventory
        .iter()
        .filter(|i| !seen.contains(&i.0))
        .copied()
        .collect::<Vec<_>>();
    let mut state = write_effective_inventory(&cleared, &remaining, now)?;
    let changed = state != view
        || !projected(snapshot, &row.account_id) && normalized_bytes_differ(&row.state_json)?;
    if !changed {
        return Ok(unchanged(snapshot, row));
    }
    // The transfer itself changes neither coin income nor login days. Only
    // AdventureData's expired capsule week can activate account challenges.
    // The source compares those units after its unchecked Int32 conversion.
    let old_units = (ulong(previous, "Capsule")? / 11_691_495) as u32 as i32;
    let new_units = (ulong(Some(&account), "Capsule")? / 11_691_495) as u32 as i32;
    if old_units != new_units {
        let mut comparison = previous.cloned().unwrap_or_else(|| json!({}));
        comparison["Capsule"] = json!(11_691_495u64);
        account = account_challenges(Some(&comparison), &account, now)?;
    }
    let mut globals = snapshot.globals.clone();
    if globals.get("AdventureAccounts").is_none() {
        globals["AdventureAccounts"] = json!({});
    }
    globals["AdventureAccounts"][row.account_id.clone()] = account;
    physical(&mut state, snapshot, &row.account_id)?;
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let next_snapshot = NativeAccountSnapshot {
        revision: snapshot.revision,
        globals: globals.clone(),
        account: snapshot.account.clone(),
        characters: snapshot.characters.clone(),
    };
    let character = commit_projection(&next_snapshot, row, &candidate, now)?;
    Ok(FragmentCollectionPlan {
        character,
        globals,
        attempted: true,
    })
}
