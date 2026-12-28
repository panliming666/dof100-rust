//! Original ordinary C44 bag consumption only. The fixed source acknowledges
//! the held consumable and updates its count; no server HP/MP value is created.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
    item: u32,
}
fn rule(item: u32) -> Option<(u8, i64)> {
    match item {
        8474 => Some((1, 0)),
        1107 => Some((6, 0)),
        1113 => Some((6, 1)),
        8 => Some((1, 2)),
        _ => None,
    }
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    let (slot_at, instance_at, item_at) = match body.len() {
        10 => (0, 2, 6),
        15 if body[2] == 0 => (0, 3, 7),
        _ => return None,
    };
    let request = Request {
        slot: u16::from_le_bytes(body.get(slot_at..slot_at + 2)?.try_into().ok()?),
        instance: u32::from_le_bytes(body.get(instance_at..instance_at + 4)?.try_into().ok()?),
        item: u32::from_le_bytes(body.get(item_at..item_at + 4)?.try_into().ok()?),
    };
    rule(request.item)?;
    Some(request)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let Some((level, _)) = rule(r.item) else {
        return Ok(None);
    };
    if row.level < level {
        return Ok(None);
    }
    let before = row.state()?;
    let mut state = before.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let slot = i32::from(r.slot);
    if bag.iter().filter(|v| v.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == slot && v.1 == i64::from(r.item))
    else {
        return Ok(None);
    };
    let stack = bag[at];
    if !crate::main_bag_moves::ordinary_recovery_consumption_safe(&state, stack) {
        return Ok(None);
    }
    let remaining = stack.2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    // Do not rewrite unrelated raw period records or opaque attributes in
    // this narrow ordinary scope. Source canonical inventory order is kept.
    let other = |mut value: Value| {
        if let Some(root) = value.as_object_mut() {
            root.remove("inventory");
        }
        value
    };
    if other(before.clone()) != other(next.clone()) {
        return Ok(None);
    }
    // Reject if the source-effective writer would change unrelated raw rows.
    let raw: Vec<Value> = before["inventory"].as_array().map_or_else(Vec::new, |v| {
        v.iter()
            .filter(|r| r.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
            .cloned()
            .collect()
    });
    let next_raw: Vec<Value> = next["inventory"].as_array().map_or_else(Vec::new, |v| {
        v.iter()
            .filter(|r| r.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
            .cloned()
            .collect()
    });
    let mut raw = raw;
    let mut next_raw = next_raw;
    raw.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    next_raw.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    if raw != next_raw {
        return Ok(None);
    }
    let mut row = row.clone();
    row.state_json = next.to_string();
    Ok(Some((row, remaining)))
}
pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now: i64,
    pub tick: i64,
    pub fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context,
    ready: &mut BTreeMap<i64, i64>,
) -> Result<Outcome, StoreError> {
    let deny = || Outcome {
        prepared: None,
        packets: vec![packet(1, 44, {
            let mut fail = vec![0, 20, 0, 0];
            fail.extend(r.instance.to_le_bytes());
            fail.extend(r.item.to_le_bytes());
            fail
        })],
    };
    let Some((_, group)) = rule(r.item) else {
        return Ok(deny());
    };
    let Some(row) = selected.filter(|_| c.current && c.legal) else {
        return Ok(deny());
    };
    if ready.get(&group).is_some_and(|until| *until > c.tick) {
        return Ok(deny());
    }
    let Some(next_tick) = c.tick.checked_add(10000) else {
        return Ok(deny());
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return Ok(deny());
    };
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != c.fixed_revision
    {
        return Ok(deny());
    }
    let (plan, remaining) = match plan(&runtime, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(deny()),
        Err(e) => return Err(e),
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &plan).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let item = if remaining == 0 {
        i64::from(u32::MAX)
    } else {
        i64::from(r.item)
    };
    let body = crate::ordinary3_pickup::item_update(
        &next.state()?,
        i32::from(r.slot),
        item,
        remaining,
        crate::repair_catalog::max_durability(
            u32::try_from(item).map_err(|_| StoreError::InvalidRecord)?,
        )?,
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    ready.insert(group, next_tick);
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(0);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(r.item.to_le_bytes());
    Ok(Outcome {
        prepared: Some(saved),
        packets: vec![packet(1, 44, ack), packet(0, 14, body)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn row(level: u8, state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "unit-fixture".into(),
            slot: 0,
            name: "恢复".into(),
            level,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    #[test]
    fn ordinary_recovery_scope_and_groups() {
        assert_eq!(rule(8474), Some((1, 0)));
        assert_eq!(rule(1107), Some((6, 0)));
        assert_eq!(rule(1113), Some((6, 1)));
        assert_eq!(rule(8), Some((1, 2)));
        assert!(rule(0).is_none());
        let r = Request {
            slot: 65,
            instance: 1,
            item: 1107,
        };
        let state = json!({"inventory":[[65,1107,2],[66,1113,1]]});
        let (next, left) = plan(&row(6, state.clone()), r, 1800000000)
            .unwrap()
            .unwrap();
        assert_eq!(left, 1);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[65, 1107, 1], [66, 1113, 1]])
        );
        assert!(
            plan(&row(5, state.clone()), r, 1800000000)
                .unwrap()
                .is_none()
        );
        let mut locked = state.clone();
        locked["inventory_locks"] = json!({"65":true});
        assert!(plan(&row(6, locked), r, 1800000000).unwrap().is_none());
        let mut unknown = state;
        unknown["inventory"][0] = json!([65, 1107, 2, 1]);
        assert!(plan(&row(6, unknown), r, 1800000000).unwrap().is_none());
    }
    // A source-metadata declaration is not use authority. Check every
    // static declaration against the admitted production allow-list without
    // executing gameplay, SQL, a real or synthetic clock, or any reward.
    #[test]
    fn ordinary_recovery_fixed_source_rule_preflight() {
        use dof100_domain::native_regular_potion_metadata::{
            potion_source_separate_action_rows, regular_potion_source_rows,
        };
        let regular = regular_potion_source_rows();
        let separate = potion_source_separate_action_rows();
        let fold = |hash: u64, field: u32| {
            field
                .to_le_bytes()
                .iter()
                .fold(hash, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
        };
        let mut all_hash = 0xcbf29ce484222325;
        let mut separate_hash = 0xcbf29ce484222325;
        let mut admitted = 0;
        for row in regular {
            for field in [
                row.item,
                row.minimum_level,
                row.delay_ms,
                row.timer_key as u32,
                u32::from(row.keep),
                row.title,
                row.second_title,
            ] {
                all_hash = fold(all_hash, field);
            }
            let expected = matches!(row.item, 8474 | 1107 | 1113 | 8);
            assert_eq!(rule(row.item).is_some(), expected);
            if let Some((min, group)) = rule(row.item) {
                assert_eq!(u32::from(min), row.minimum_level);
                assert_eq!(group, i64::from(row.timer_key));
                assert_eq!(row.delay_ms, 10000);
                assert!(!row.keep);
                assert_eq!((row.title, row.second_title), (0, 0));
                admitted += 1;
            }
        }
        for &item in separate {
            separate_hash = fold(separate_hash, item);
            assert!(rule(item).is_none());
        }
        assert_eq!((regular.len(), separate.len(), admitted), (83, 93, 4));
        assert_eq!(
            (all_hash, separate_hash),
            (0x044067757bf506f1, 0x2e529229cc88b165)
        );
        println!(
            "NATIVE_REGULAR_POTION_RULES_PASS ordinary={admitted} regular={} separate={} aggregate={all_hash:016x}/{separate_hash:016x}",
            regular.len(),
            separate.len()
        );
    }
    #[test]
    fn ordinary_recovery_third_group_preserves_ordinary_stack() {
        let request = Request {
            slot: 69,
            instance: 1,
            item: 8,
        };
        let state = json!({"inventory":[[69,8,2],[65,8474,1],[66,1107,1],[68,1113,1]]});
        let (next, left) = plan(&row(1, state.clone()), request, 1800000000)
            .unwrap()
            .unwrap();
        assert_eq!(left, 1);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[65, 8474, 1], [66, 1107, 1], [68, 1113, 1], [69, 8, 1]])
        );
        let mut locked = state.clone();
        locked["inventory_locks"] = json!({"69":true});
        assert!(
            plan(&row(1, locked), request, 1800000000)
                .unwrap()
                .is_none()
        );
        let mut unknown = state;
        unknown["inventory"][0] = json!([69, 8, 2, 1]);
        assert!(
            plan(&row(1, unknown), request, 1800000000)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn ordinary_recovery_last_copy_preserves_other_rows() {
        let r = Request {
            slot: 3,
            instance: 1,
            item: 8474,
        };
        let (next, left) = plan(
            &row(1, json!({"inventory":[[3,8474,1],[66,1113,1]]})),
            r,
            1800000000,
        )
        .unwrap()
        .unwrap();
        assert_eq!(left, 0);
        assert_eq!(next.state().unwrap()["inventory"], json!([[66, 1113, 1]]));
    }
}
