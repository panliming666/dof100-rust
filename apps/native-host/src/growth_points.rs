//! The growth voucher is a character reward. Keep its balance independent
//! of paid account Cera. All changes commit with the character snapshot.
use crate::store::{CharacterRecord, StoreError};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub(crate) const ITEM: i64 = 2_681_762;
const KEY: &str = "growth_trade_points";
const BAD: StoreError = StoreError::InvalidRecord;

pub(crate) fn balance(state: &Value) -> Result<u32, StoreError> {
    match state.get(KEY) {
        None => Ok(0),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= i32::MAX as u64)
            .map(|n| n as u32)
            .ok_or(BAD),
    }
}

pub(crate) fn credit(state: &mut Value, count: i64) -> Result<i64, StoreError> {
    let value = i64::from(balance(state)?)
        .checked_add(count)
        .filter(|v| count > 0 && *v <= i64::from(i32::MAX))
        .ok_or(BAD)?;
    state[KEY] = json!(value);
    Ok(value)
}

fn take_unlocked(state: &mut Value) -> Result<bool, StoreError> {
    let Some(rows) = state["inventory"].as_array() else {
        return Ok(false);
    };
    let mut seen = BTreeSet::new();
    let mut remove = BTreeSet::new();
    let mut sum = 0i64;
    for r in rows {
        let Some(slot) = r[0].as_i64().and_then(|v| i32::try_from(v).ok()) else {
            return Ok(false);
        };
        if !seen.insert(slot) {
            return Ok(false);
        }
        if r[1] != ITEM {
            continue;
        }
        if !(121..=176).contains(&slot)
            || r.as_array().is_none_or(|v| v.len() != 3)
            || crate::main_bag_moves::growth_slot_evidence(state, slot)
            || ["inventory_locks", "equipment_lock", "sort_lock"]
                .iter()
                .any(|k| state[*k].get(slot.to_string()).is_some())
        {
            continue;
        }
        let Some(n) = r[2].as_i64().filter(|v| (1..=1_000_000_000).contains(v)) else {
            return Ok(false);
        };
        sum = sum.checked_add(n).ok_or(BAD)?;
        remove.insert(slot);
    }
    if sum == 0 || sum + i64::from(balance(state)?) > i64::from(i32::MAX) {
        return Ok(false);
    }
    credit(state, sum)?;
    state["inventory"]
        .as_array_mut()
        .ok_or(BAD)?
        .retain(|r| !remove.contains(&(r[0].as_i64().unwrap_or(-1) as i32)));
    Ok(true)
}

pub(crate) fn migrate(mut row: CharacterRecord) -> Result<CharacterRecord, StoreError> {
    if crate::campaign86::s_profile() {
        let mut state = row.state()?;
        if take_unlocked(&mut state)? {
            row.state_json = crate::source_state_json::state(&state)?;
        }
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_stacks_selection_is_idempotent() {
        let mut state =
            json!({"cera":123,"inventory":[[132,ITEM,31000],[121,ITEM,1000],[133,490986800,5000]]});
        assert!(take_unlocked(&mut state).unwrap());
        assert!(!take_unlocked(&mut state).unwrap());
        assert_eq!(balance(&state).unwrap(), 32000);
        assert_eq!(state["inventory"], json!([[133, 490986800, 5000]]));
        assert_eq!(state["cera"], 123);
    }
    #[test]
    fn protected_or_invalid_records_never_award_points() {
        for mut state in [
            json!({"inventory":[[132,ITEM,1]],"sort_lock":{"132":ITEM}}),
            json!({"inventory":[[132,ITEM,1]],"inventory_locks":{"132":true}}),
            json!({"inventory":[[132,ITEM,1],[132,ITEM,1]]}),
            json!({"inventory":[[132,ITEM,0]]}),
            json!({"inventory":[[132,ITEM,3]],KEY:i32::MAX}),
        ] {
            let original = state.clone();
            assert!(!take_unlocked(&mut state).unwrap());
            assert_eq!(state, original);
        }
    }
}
