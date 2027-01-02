//! Gitee LocalInventorySort.PlanSpecial: list 1 / category 8. A permutation
//! moves existing instances; it never reconstructs gifts or their timers.
use crate::{
    avatar_inventory::{self, Avatar},
    bag_protection::{self, Plan, Request},
    personal_cargo_sort::SortResult,
    store::{CharacterRecord, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(crate) fn request(body: &[u8]) -> Option<u8> {
    if !crate::campaign86::s_profile() {
        return None;
    }
    match body {
        [6, 0, 0, 0, 16, 1, 24, 8, 32, order] => Some(*order),
        _ => None,
    }
}
fn ack(ok: bool) -> EntryPacket {
    let mut response = crate::main_bag_sort::ack(ok);
    let len = response.body.len();
    response.body[len - 3] = 1;
    response
}
fn key(slot: i32) -> String {
    (65536 + slot).to_string()
}
fn pinned(state: &Value, item: &Avatar) -> bool {
    state[bag_protection::POSITION][key(item.slot)] == item.item
}
pub(crate) fn pin(row: &CharacterRecord, r: Request) -> Result<Plan, StoreError> {
    let mut state = row.state()?;
    let at = i32::from(r.slot);
    let field = bag_protection::POSITION;
    if at >= 120 + i32::from(avatar_inventory::extra_slots(&state))
        || !(state[field].is_null() || state[field].is_object())
    {
        return Ok(Plan::Reject);
    }
    let k = key(at);
    if r.opcode == 705 {
        let items = avatar_inventory::read_bag(&state);
        let mut same = items.iter().filter(|x| x.slot == at);
        let Some(a) = same.next() else {
            return Ok(Plan::Reject);
        };
        if same.next().is_some() {
            return Ok(Plan::Reject);
        }
        if pinned(&state, a) {
            return Ok(Plan::Keep);
        }
        state[field][k] = json!(a.item);
    } else if state
        .get_mut(field)
        .and_then(Value::as_object_mut)
        .and_then(|v| v.shift_remove(&k))
        .is_none()
    {
        return Ok(Plan::Keep);
    }
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(Plan::Save(next))
}
pub(crate) fn pins(row: &CharacterRecord) -> Result<Vec<EntryPacket>, StoreError> {
    if !crate::campaign86::s_profile() || !row.state_json.contains(bag_protection::POSITION) {
        return Ok(vec![]);
    }
    let state = row.state()?;
    Ok(avatar_inventory::read_bag(&state)
        .iter()
        .filter(|a| a.slot <= 511 && pinned(&state, a))
        .map(|a| {
            let mut body = bag_protection::reply(a.slot as u16);
            body[1] = 1;
            EntryPacket {
                opcode: 705,
                class: 1,
                body,
                compressed: false,
            }
        })
        .collect())
}
// Manual bag swaps carry the sort pin with the existing copy. A move into
// the worn list releases it, so a returned costume never inherits a stale pin.
pub(crate) fn drag(state: &mut Value, old: &[Avatar], new: &[Avatar], a: i32, b: Option<i32>) {
    if !crate::campaign86::s_profile() {
        return;
    }
    let Some(map) = state
        .get_mut(bag_protection::POSITION)
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let first = map.shift_remove(&key(a));
    let second = b.and_then(|b| map.shift_remove(&key(b)));
    let mut restore = |from, to, item: Option<Value>| {
        if let Some(id) = item.and_then(|v| v.as_i64())
            && old.iter().any(|x| x.slot == from && x.item == id)
            && new.iter().any(|x| x.slot == to && x.item == id)
        {
            map.insert(key(to), json!(id));
        }
    };
    if let Some(b) = b {
        restore(a, b, first);
        restore(b, a, second);
    } else {
        restore(a, a, first);
    }
}
fn grade(id: i64) -> i64 {
    // AradForge R [rarity] overrides; Gitee defaults to 0 for absent fields.
    static TABLE: OnceLock<Vec<[i64; 3]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("avatar_sort_grade_s.json")).expect("avatar rarity")
    });
    let ix = table.partition_point(|r| r[1] < id);
    table.get(ix).filter(|r| r[0] <= id).map_or(0, |r| r[2])
}
fn sorted(row: &CharacterRecord, order: u8) -> Result<Option<CharacterRecord>, StoreError> {
    if !matches!(order, 0 | 1 | 3) {
        return Ok(None);
    }
    let mut state = row.state()?;
    let cap = 120 + i32::from(avatar_inventory::extra_slots(&state));
    let bag = avatar_inventory::read_bag(&state);
    if state
        .get("avatar_inventory")
        .is_some_and(|v| !v.is_null() && v.as_array().is_none_or(|r| r.len() != bag.len()))
        || bag.iter().any(|a| a.slot >= cap)
        || bag.iter().map(|a| a.slot).collect::<BTreeSet<_>>().len() != bag.len()
    {
        return Ok(None);
    }
    let fixed = bag
        .iter()
        .filter(|a| {
            pinned(&state, a)
                || [bag_protection::EQUIPMENT, "inventory_locks"]
                    .iter()
                    .any(|k| state[*k].get(key(a.slot)).is_some())
        })
        .map(|a| a.slot)
        .collect::<BTreeSet<_>>();
    let mut moving = bag
        .iter()
        .filter(|a| !fixed.contains(&a.slot))
        .collect::<Vec<_>>();
    match order {
        1 => moving.sort_by_key(|a| (-grade(a.item), a.item, a.slot)),
        3 => {
            let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
            if moving.iter().any(|a| catalog.avatar_slot(a.item).is_none()) {
                return Ok(None);
            }
            moving.sort_by_key(|a| (catalog.avatar_slot(a.item), a.item, a.slot));
        }
        _ => moving.sort_by_key(|a| a.slot),
    }
    let changes = moving
        .iter()
        .zip((0..cap).filter(|s| !fixed.contains(s)))
        .filter(|(a, to)| a.slot != *to)
        .map(|(a, to)| (a.slot, to))
        .collect::<BTreeMap<_, _>>();
    if changes.is_empty() {
        return Ok(Some(row.clone()));
    }
    if !crate::skill_switch_projection::sort_avatar_refs(&mut state, row, &changes)? {
        return Ok(None);
    }
    if !state["avatar_dyes"].is_null() {
        let Some(map) = state["avatar_dyes"].as_object_mut() else {
            return Ok(None);
        };
        let src = map.clone();
        for (&from, &to) in &changes {
            map.shift_remove(&from.to_string());
            map.shift_remove(&to.to_string());
        }
        for (&from, &to) in &changes {
            if let Some(v) = src.get(&from.to_string()) {
                map.insert(to.to_string(), v.clone());
            }
        }
    }
    let entries = state["avatar_inventory"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?;
    for e in entries.iter_mut() {
        let slot = e[0].as_i64().ok_or(StoreError::InvalidRecord)? as i32;
        if let Some(to) = changes.get(&slot) {
            e[0] = json!(to);
        }
    }
    entries.sort_by_key(|e| e[0].as_i64());
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(next))
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    order: u8,
    now: i64,
    fixed: Option<i64>,
) -> Result<Option<SortResult>, StoreError> {
    let denied = || {
        Ok(Some(SortResult {
            prepared: None,
            packets: vec![ack(false)],
        }))
    };
    let Some(row) = row else {
        return denied();
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(before) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return denied();
    };
    let runtime = if before == row {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(before)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)? != fixed
    {
        return denied();
    }
    let Some(next) = sorted(&runtime, order)? else {
        return denied();
    };
    let mut packets = vec![
        EntryPacket {
            class: 0,
            opcode: 13,
            body: avatar_inventory::bag_body(&next, now)?,
            compressed: false,
        },
        ack(true),
    ];
    packets.extend(pins(&next)?);
    let prepared = if runtime == next {
        None
    } else {
        let physical = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
        let projected =
            crate::selection_switch::commit_projection(&snapshot, before, &physical, now)?;
        match store.save_native_character_no_cera_delta_stage(&snapshot, &projected) {
            Ok(saved) => Some(saved),
            Err(
                StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord,
            ) => return denied(),
            Err(e) => return Err(e),
        }
    };
    Ok(Some(SortResult { prepared, packets }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn role() -> CharacterRecord {
        CharacterRecord{id:1,account_id:"avatar-fixture".into(),slot:0,favorite_slot:0,name:"Local".into(),level:86,job:0,other:Default::default(),state_json:json!({
  "avatar_inventory":[[46,101500807,3,100,1,15],[40,101510965,3,101,1,0],[41,101500846,3,102,1,15]],
  "avatar_dyes":{"40":{"Item":101510965,"Color":5},"65536":{"Item":7,"Color":1}},
  "sort_lock":{"120":490711027,"131076":3330}
  }).to_string()}
    }
    #[test]
    #[ignore = "private S profile"]
    fn starter86_s_avatar_sort_log_request_and_replay() {
        assert_eq!(request(&[6, 0, 0, 0, 16, 1, 24, 8, 32, 0]), Some(0));
        assert_eq!(request(&[6, 0, 0, 0, 16, 0, 24, 8, 32, 0]), None);
        let Plan::Save(row) = pin(
            &role(),
            Request {
                opcode: 705,
                slot: 46,
            },
        )
        .unwrap() else {
            panic!()
        };
        let after = sorted(&row, 0).unwrap().unwrap();
        assert_eq!(pins(&after).unwrap()[0].body, [1, 1, 46, 0, 0, 0, 0, 0]);
        let mut s = after.state().unwrap();
        let old = avatar_inventory::read_bag(&s);
        let mut new = old.clone();
        new[2].slot = 0;
        new[0].slot = 46;
        drag(&mut s, &old, &new, 46, Some(0));
        assert!(pinned(&s, &new[2]));
        assert!(!pinned(&s, &new[0]));
    }
    #[test]
    fn starter86_avatar_sort_lock_relogin_preserves_copies() {
        let before = role();
        let Plan::Save(pinned_row) = pin(
            &before,
            Request {
                slot: 46,
                opcode: 705,
            },
        )
        .unwrap() else {
            panic!("pin");
        };
        assert_eq!(ack(true).body, [1, 4, 0, 0, 0, 8, 1, 16, 0]);
        for order in [0, 1, 3] {
            let next = sorted(&pinned_row, order).unwrap().unwrap();
            let s = next.state().unwrap();
            let bag = avatar_inventory::read_bag(&s);
            assert_eq!(bag.iter().map(|a| a.slot).collect::<Vec<_>>(), [0, 1, 46]);
            assert!(pinned(&s, &bag[2]));
            assert_eq!(bag[2].item, 101500807);
            let idx = if order == 0 {
                0
            } else if order == 3 {
                1
            } else {
                usize::from(grade(101500846) >= grade(101510965))
            };
            assert_eq!(bag[idx].item, 101510965);
            assert_eq!(s["avatar_dyes"][idx.to_string()]["Color"], 5);
            assert_eq!(s["avatar_dyes"]["65536"]["Color"], 1);
            assert_eq!(s["sort_lock"]["120"], 490711027);
            assert_eq!(s["sort_lock"]["131076"], 3330);
            let Plan::Save(unpinned) = pin(
                &next,
                Request {
                    slot: 46,
                    opcode: 706,
                },
            )
            .unwrap() else {
                panic!("unlock");
            };
            let final_row = sorted(&unpinned, 0).unwrap().unwrap();
            assert_eq!(final_row.state().unwrap()["avatar_inventory"][2][0], 2);
        }
        assert!(sorted(&before, 2).unwrap().is_none());
        assert!(matches!(
            pin(
                &before,
                Request {
                    slot: 45,
                    opcode: 705
                }
            )
            .unwrap(),
            Plan::Reject
        ));
    }
}
