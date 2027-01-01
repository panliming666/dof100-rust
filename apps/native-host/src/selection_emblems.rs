//! Earlier growth rewards placed avatar emblems on quick or consumable slots.
//! Migrate entire stacks into empty positions in the common C# / Gitee range.
//! No merging, expiry renewal, new items or replacement of hidden slot records.
use crate::store::{CharacterRecord, StoreError};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const LOCKS: [&str; 3] = ["sort_lock", "inventory_locks", "equipment_lock"];

fn vacant(state: &Value, slot: i32) -> bool {
    !crate::main_bag_moves::growth_slot_evidence(state, slot) && !switch_ref(state, slot)
}

fn switch_ref(state: &Value, slot: i32) -> bool {
    state["skill_switch_cn"]["Parts"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|r| r["List"] == 0 && r["Slot"] == slot))
}

pub(crate) fn migrate(row: &CharacterRecord, now: i64) -> Result<CharacterRecord, StoreError> {
    if !crate::campaign86::p_profile() {
        return Ok(row.clone());
    }
    let mut state = row.state()?;
    let Some(raw) = state["inventory"].as_array() else {
        return Ok(row.clone());
    };
    if !crate::ordinary_starter_disassembly::canonical_position_metadata(&state) {
        return Ok(row.clone());
    }
    let mut unstamped = state.clone();
    for field in LOCKS {
        unstamped
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .shift_remove(field);
    }
    let mut used = BTreeSet::new();
    let mut moves = Vec::new();
    for (index, record) in raw.iter().enumerate() {
        let (Some(slot), Some(item), Some(count)) =
            (record[0].as_i64(), record[1].as_i64(), record[2].as_i64())
        else {
            return Ok(row.clone());
        };
        if !matches!(slot, 1 | 3..=362)
            || !used.insert(slot as i32)
            || record.as_array().is_none_or(|r| r.len() != 3)
            || !(1..=i64::from(u32::MAX)).contains(&item)
            || !(1..=i64::from(i32::MAX)).contains(&count)
        {
            return Ok(row.clone());
        }
        if !matches!(slot,3..=8|65..=120)
            || crate::bag_protection::known_category(item)? != Some((289, 344))
            || !crate::period_inventory::visible(&state, slot as i32, item, false, now)
            || !vacant(&unstamped, slot as i32)
        {
            continue;
        }
        let key = slot.to_string();
        // Equipment, enhancement and expiry records are never ordinary
        // emblem metadata. Leave ambiguous source stacks alone.
        if [
            "durability",
            "unsealed",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
        ]
        .iter()
        .any(|field| state[*field].get(&key).is_some())
            || LOCKS.iter().any(|f| {
                state[*f]
                    .get(&key)
                    .is_some_and(|v| !v.is_boolean() && v.as_i64() != Some(item))
            })
        {
            continue;
        }
        moves.push((index, key));
    }
    if moves.is_empty() {
        return Ok(row.clone());
    }
    let free: Vec<_> = (289..=344)
        .filter(|slot| !used.contains(slot) && vacant(&state, *slot))
        .collect();
    if free.is_empty() {
        return Ok(row.clone());
    }
    for ((index, key), dest) in moves.into_iter().zip(free) {
        state["inventory"][index][0] = json!(dest);
        for field in LOCKS {
            if let Some(map) = state.get_mut(field).and_then(Value::as_object_mut)
                && let Some(lock) = map.shift_remove(&key)
            {
                map.insert(dest.to_string(), lock);
            }
        }
    }
    state["inventory"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?
        .sort_by_key(|r| r[0].as_i64());
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_relocate_old_emblems_without_overwriting_hidden_or_pinned_rows() {
        let mut row = crate::ordinary_hell::tests::fixture(json!([
            [4, 10088976, 1],
            [67, 490718786, 3],
            [70, 490718786, 1],
            [75, 1085, 2],
            [289, 2520028, 1]
        ]))
        .characters
        .remove(0);
        let mut state = row.state().unwrap();
        state["sort_lock"] = json!({"67":490718786,"290":2520034});
        state["equipment_lock"] = json!({"4":10088976});
        state["inventory_locks"] = json!({"67":true});
        state["durability"] = json!({"291":5});
        state["adventure_item_expiry"] = json!({"70":[490718786,1900000000]});
        row.state_json = state.to_string();
        let next = migrate(&row, 1800000000).unwrap();
        let actual = next.state().unwrap();
        assert_eq!(
            actual["inventory"],
            json!([
                [70, 490718786, 1],
                [75, 1085, 2],
                [289, 2520028, 1],
                [292, 10088976, 1],
                [293, 490718786, 3]
            ])
        );
        assert_eq!(actual["sort_lock"], json!({"293":490718786,"290":2520034}));
        assert_eq!(actual["equipment_lock"], json!({"292":10088976}));
        assert_eq!(actual["inventory_locks"], json!({"293":true}));
        assert_eq!(actual["durability"], state["durability"]);
        assert_eq!(migrate(&next, 1800000000).unwrap(), next);
        let mut ambiguous = row.clone();
        let mut links = state.clone();
        links["other_links"] = json!({"source":67,"target":4});
        ambiguous.state_json = links.to_string();
        assert_eq!(migrate(&ambiguous, 1800000000).unwrap(), ambiguous);
        for slot in 290..=344 {
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .push(json!([slot, 2520034, 1]));
        }
        row.state_json = state.to_string();
        assert_eq!(migrate(&row, 1800000000).unwrap(), row);
    }
}
