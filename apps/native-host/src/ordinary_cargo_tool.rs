//! Original standalone silver/gold personal warehouse tools, one existing
//! held copy, one owner-bound atomic save. No box, acquisition, Pass opening,
//! purchase, fee, shared warehouse or other growth supply route.
use crate::{
    personal_cargo::cargo_capacity,
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const fn target(item: u32) -> Option<u16> {
    match item {
        110 => Some(2),
        68 => Some(4),
        _ => None,
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
    item: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    // This is only the original normal C44 shape. The other source
    // action route has separate semantics and is not admitted here.
    if body.len() != 15 || body[2] != 0 {
        return None;
    }
    let item = u32::from_le_bytes(body[7..11].try_into().ok()?);
    target(item)?;
    Some(Request {
        slot: u16::from_le_bytes(body[..2].try_into().ok()?),
        instance: u32::from_le_bytes(body[3..7].try_into().ok()?),
        item,
    })
}
fn stage(state: &Value) -> Option<u16> {
    match state.get("personal_cargo_expansion_stage") {
        None => Some(0),
        Some(value) => u16::try_from(value.as_i64()?).ok().filter(|v| *v <= 16),
    }
}
fn valid_current_cargo(state: &Value, now: i64) -> bool {
    let raw = match state.get("personal_cargo_items") {
        None => return true,
        Some(v) if v.is_null() => return true,
        Some(v) => match v.as_array() {
            Some(rows) => rows,
            None => return false,
        },
    };
    let Ok(visible) = crate::personal_cargo::rows(state, now) else {
        return false;
    };
    let mut seen = BTreeSet::new();
    visible.len() == raw.len()
        && raw.len() <= usize::from(cargo_capacity(state))
        && visible.iter().all(|&row| {
            row.0 >= 0
                && row.0 < i32::from(cargo_capacity(state))
                && row.1 > 0
                && row.2 > 0
                && seen.insert(row.0)
                && exact_triple(state, true, row)
        })
}
fn other_state(mut state: Value) -> Value {
    if let Some(root) = state.as_object_mut() {
        root.remove("inventory");
        root.remove("personal_cargo_expansion_stage");
    }
    state
}
fn unrelated_rows(state: &Value, slot: i32) -> Option<Vec<Value>> {
    let mut rows = state["inventory"]
        .as_array()?
        .iter()
        .filter(|v| v.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
        .cloned()
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    Some(rows)
}
fn plan(
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let Some(wanted) = target(request.item) else {
        return Ok(None);
    };
    let before = row.state()?;
    let Some(current) = stage(&before) else {
        return Ok(None);
    };
    if current >= wanted || row.level == 0 || !valid_current_cargo(&before, now) {
        return Ok(None);
    }
    let slot = i32::from(request.slot);
    if !((3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(&before)).contains(&slot))
        || crate::tutorial_flags::locked(&before, slot)
        || crate::period_inventory::classify(i64::from(request.item)) != 0
        || unmapped(&before, false)
        || slot_evidence(&before, slot)
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&before, now);
    let mut seen = BTreeSet::new();
    if bag.iter().any(|r| !seen.insert(r.0)) {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|r| r.0 == slot && r.1 == i64::from(request.item))
    else {
        return Ok(None);
    };
    if bag[at].2 <= 0 || bag[at].2 > i64::from(i32::MAX) || !exact_triple(&before, false, bag[at]) {
        return Ok(None);
    }
    let raw = unrelated_rows(&before, slot);
    if raw.is_none() {
        return Ok(None);
    }
    let mut state = before.clone();
    let remaining = bag[at].2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    next["personal_cargo_expansion_stage"] = json!(wanted);
    if stage(&next) != Some(wanted)
        || cargo_capacity(&next) != 8 + 16 * wanted
        || other_state(before.clone()) != other_state(next.clone())
        || raw != unrelated_rows(&next, slot)
    {
        return Ok(None);
    }
    let mut visible = crate::tutorial_flags::inventory(&next, now);
    bag.sort_unstable();
    visible.sort_unstable();
    if visible != bag {
        return Ok(None);
    }
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    Ok(Some((candidate, remaining)))
}

pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now: i64,
    pub fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn denied(
    request: Request,
    current: Option<&CharacterRecord>,
    now: i64,
) -> Result<Outcome, StoreError> {
    // Source transport copies normal long C44 request[2..11] into
    // the failure suffix, preserving the original client correlation.
    let mut fail = vec![0, 20, 0, 0];
    fail.extend(request.instance.to_le_bytes());
    fail.extend(request.item.to_le_bytes());
    let mut packets = vec![packet(1, 44, fail)];
    // The source explains a failure only for the actual currently held
    // standalone tool. No body hint or wrong/stale owner reveals a row.
    if let Some(row) = current
        && let Ok(state) = row.state()
        && let Some(wanted) = target(request.item)
        && let Some(current_stage) = stage(&state)
    {
        let slot = i32::from(request.slot);
        let mut held = crate::tutorial_flags::inventory(&state, now)
            .into_iter()
            .filter(|v| v.0 == slot);
        if held
            .next()
            .is_some_and(|v| v.1 == i64::from(request.item) && v.2 > 0)
            && held.next().is_none()
        {
            let reason = if current_stage >= wanted {
                format!("金库已有 {} 格，无需扩展。", cargo_capacity(&state))
            } else {
                "金库未扩展，请在城镇检查道具锁和道具所在格后重试。".into()
            };
            crate::mailbox_commands::activity(&mut packets, &(reason + "扩展工具已保留。"), true)?;
        }
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
fn success_packets(
    row: &CharacterRecord,
    request: Request,
    remaining: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let state = row.state()?;
    let item = if remaining == 0 {
        u32::MAX
    } else {
        request.item
    };
    let update = crate::ordinary3_pickup::item_update(
        &state,
        i32::from(request.slot),
        i64::from(item),
        remaining,
        crate::repair_catalog::max_durability(item)?,
    )?;
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend(request.item.to_le_bytes());
    let capacity = cargo_capacity(&state);
    let mut expanded = 1u16.to_le_bytes().to_vec();
    expanded.extend(capacity.to_le_bytes());
    let mut packets = vec![
        packet(1, 44, ack),
        packet(0, 14, update),
        packet(0, 66, expanded),
    ];
    crate::mailbox_commands::activity(
        &mut packets,
        &format!("{} 的金库已扩展到 {} 格。", row.name, capacity),
        true,
    )?;
    Ok(packets)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| context.current && context.legal) else {
        return denied(request, None, context.now);
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return denied(request, None, context.now);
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
            != context.fixed_revision
    {
        return denied(request, None, context.now);
    }
    let (plan, remaining) = match plan(&runtime, request, context.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return denied(request, Some(&runtime), context.now);
        }
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan).and_then(
        |candidate| {
            crate::selection_switch::commit_projection(&snapshot, physical, &candidate, context.now)
        },
    )?;
    // Construct all original replies before the single save. An invalid
    // serialization cannot consume the existing tool without its outcome.
    let packets = success_packets(&next, request, remaining)?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return denied(request, Some(&runtime), context.now);
        }
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn row(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "ordinary-tool-fixture".into(),
            slot: 0,
            name: "仓储".into(),
            level: 1,
            job: 0,
            favorite_slot: 0,
            state_json: state.to_string(),
            other: BTreeMap::new(),
        }
    }
    fn state(item: u32, current: u16, count: i64) -> Value {
        json!({"inventory":[[65,item,count],[66,1107,3]],
            "personal_cargo_items":[[0,8474,2]],"personal_cargo_expansion_stage":current,
            "inventory_expansion_stage":0,"gold":7,"cera":0})
    }
    fn request(item: u32) -> Request {
        Request {
            slot: 65,
            instance: 0,
            item,
        }
    }
    #[test]
    fn existing_warehouse_tools_consume_one_and_advance_only_original_stage() {
        let now = 1_800_000_000;
        for (item, wanted) in [(110, 2), (68, 4)] {
            for current in 0..wanted {
                for count in [1, 2] {
                    let original_state = state(item, current, count);
                    let original = row(original_state.clone());
                    let (saved, remaining) = plan(&original, request(item), now).unwrap().unwrap();
                    assert_eq!(remaining, count - 1);
                    let actual = saved.state().unwrap();
                    let mut expected = original_state.clone();
                    expected["personal_cargo_expansion_stage"] = json!(wanted);
                    expected["inventory"] = if count == 1 {
                        json!([[66, 1107, 3]])
                    } else {
                        json!([[65, item, count - 1], [66, 1107, 3]])
                    };
                    assert_eq!(actual, expected);
                    assert_eq!(original.state().unwrap(), original_state);
                    assert!(plan(&saved, request(item), now).unwrap().is_none());
                    let replies = success_packets(&saved, request(item), remaining).unwrap();
                    assert_eq!(
                        replies
                            .iter()
                            .map(|p| (p.class, p.opcode))
                            .collect::<Vec<_>>(),
                        vec![(1, 44), (0, 14), (0, 66), (0, 488), (0, 488)]
                    );
                    assert_eq!(replies[0].body.len(), 12);
                    assert_eq!(replies[0].body[1..3], 65u16.to_le_bytes());
                    assert_eq!(replies[0].body[8..12], item.to_le_bytes());
                    assert_eq!(
                        replies[1].body[5..9],
                        (if count == 1 { u32::MAX } else { item }).to_le_bytes()
                    );
                    assert_eq!(replies[1].body[9..13], ((count - 1) as u32).to_le_bytes());
                    assert_eq!(replies[2].body, [1, 0, (8 + 16 * wanted) as u8, 0]);
                    assert_eq!(replies[3].body[0], 2);
                    assert_eq!(replies[4].body[0], 3);
                }
            }
        }
    }
    #[test]
    fn warehouse_tool_rejects_wrong_or_opaque_holding_without_any_state_change() {
        let now = 1_800_000_000;
        for (item, wanted) in [(110, 2), (68, 4)] {
            let baseline = state(item, 0, 1);
            for (key, value) in [
                ("personal_cargo_expansion_stage", json!(wanted)),
                ("personal_cargo_expansion_stage", json!(16)),
                ("personal_cargo_expansion_stage", json!(1.5)),
                ("inventory_locks", json!({"65":true})),
                ("adventure_item_expiry", json!({"65":[item,now+1]})),
                ("unknown_slot_metadata", json!({"65":{"opaque":1}})),
                ("inventory", json!([[65, item, 1], [65, item, 1]])),
                ("inventory", json!([[65, 8474, 1]])),
                ("inventory", json!([[65, item, 0]])),
                ("personal_cargo_items", json!([[8, 8474, 2]])),
            ] {
                let mut state = baseline.clone();
                state[key] = value;
                let original = row(state.clone());
                assert!(
                    plan(&original, request(item), now).unwrap().is_none(),
                    "{key}"
                );
                assert_eq!(original.state().unwrap(), state);
            }
            for slot in [1, 9, 64, 97, 177] {
                let mut state = baseline.clone();
                state["inventory"] = json!([[slot, item, 1]]);
                let original = row(state.clone());
                assert!(
                    plan(
                        &original,
                        Request {
                            slot,
                            ..request(item)
                        },
                        now
                    )
                    .unwrap()
                    .is_none()
                );
                assert_eq!(original.state().unwrap(), state);
            }
            let existing = row(state(item, wanted, 1));
            let failure = denied(request(item), Some(&existing), now).unwrap();
            assert_eq!(
                failure
                    .packets
                    .iter()
                    .map(|p| (p.class, p.opcode))
                    .collect::<Vec<_>>(),
                vec![(1, 44), (0, 488), (0, 488)]
            );
            let mut expected = vec![0, 20, 0, 0];
            expected.extend(0u32.to_le_bytes());
            expected.extend(item.to_le_bytes());
            assert_eq!(failure.packets[0].body, expected);
            assert!(failure.prepared.is_none());
            assert_eq!(denied(request(item), None, now).unwrap().packets.len(), 1);
        }
    }
    #[test]
    fn warehouse_tool_parser_admits_only_normal_source_c44_tool_shape() {
        for item in [110u32, 68] {
            let mut body = [0; 15];
            body[..2].copy_from_slice(&65u16.to_le_bytes());
            body[7..11].copy_from_slice(&item.to_le_bytes());
            assert!(parse(&body).is_some());
            assert!(parse(&body[..10]).is_none());
            body[2] = 1;
            assert!(parse(&body).is_none());
            body[2] = 0;
            body[7..11].copy_from_slice(&490710285u32.to_le_bytes());
            assert!(parse(&body).is_none());
        }
    }
}
