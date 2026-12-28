//! Fixed-source ordinary 416 fatigue potion only. A real current owner
//! may consume one existing permanent copy under the original natural-day,
//! cooldown and fatigue limits. No source, service or other potion is opened.
use crate::{
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError, fatigue_day},
    town_entry::EntryPacket,
};
use dof100_domain::{
    FatigueDay,
    native_fatigue_potion_metadata::{
        OriginalFatiguePotionClassification, OriginalFatiguePotionMetadata,
        original_fatigue_potion_classification,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ITEM: u32 = 416;
const LIMIT: i32 = 156;
fn rule() -> Option<OriginalFatiguePotionMetadata> {
    let OriginalFatiguePotionClassification::Catalogued(rule) =
        original_fatigue_potion_classification(ITEM)
    else {
        return None;
    };
    (rule.template == ITEM
        && rule.amount == 50
        && rule.daily_raw == 3
        && rule.cooldown_ms == 1000
        && rule.min_level == 1
        && rule.max_level == 100
        && rule.below_raw == 106)
        .then_some(rule)
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    // Both original C44 forms normalize to the same main-bag request. This
    // exact item never enters another list or the source C507 action.
    let (instance_at, item_at) = match body.len() {
        10 => (2, 6),
        15 if body[2] == 0 => (3, 7),
        _ => return None,
    };
    if u32::from_le_bytes(body.get(item_at..item_at + 4)?.try_into().ok()?) != ITEM {
        return None;
    }
    Some(Request {
        slot: u16::from_le_bytes(body[..2].try_into().ok()?),
        instance: u32::from_le_bytes(body.get(instance_at..instance_at + 4)?.try_into().ok()?),
    })
}
fn valid_clock(now_ms: u64) -> Option<(i64, i64, String)> {
    let millis = i64::try_from(now_ms).ok()?;
    if millis <= 0 {
        return None;
    }
    let seconds = millis / 1000;
    let day = fatigue_day(FatigueDay::from_unix_seconds(seconds).ordinal());
    crate::period_inventory::date_ordinal(&day)?;
    Some((millis, seconds, day))
}
fn current_limit(state: &Value) -> bool {
    match state.get("fatigue_limit") {
        None => true,
        Some(value) => value.as_i64() == Some(i64::from(LIMIT)),
    }
}
fn next_receipt(
    state: &Value,
    day: &str,
    millis: i64,
    rule: OriginalFatiguePotionMetadata,
) -> Option<Value> {
    let mut uses = match state.get("fatigue_potions") {
        None | Some(Value::Null) => json!({}),
        Some(value) if value.is_object() => value.clone(),
        _ => return None,
    };
    let slot = uses.get("416");
    let mut count = 0i32;
    if let Some(value) = slot.filter(|v| !v.is_null()) {
        let receipt = value.as_object()?;
        if receipt.len() != 3 {
            return None;
        }
        let stamp = receipt.get("day")?.as_str()?;
        let prior_day = crate::period_inventory::date_ordinal(stamp)?;
        let current_day = crate::period_inventory::date_ordinal(day)?;
        let ready = receipt.get("ready")?.as_i64()?;
        count = i32::try_from(receipt.get("count")?.as_i64()?).ok()?;
        // A source real receipt must be structurally valid, not reset by an
        // invalid/future stamp. Check the original cooldown before old-day
        // count rollover, even if the receipt belongs to an older day.
        if prior_day > current_day || ready < 0 || ready > millis || count < 0 {
            return None;
        }
        if prior_day != current_day {
            count = 0;
        }
    }
    if u32::try_from(count).ok()? >= rule.daily_raw {
        return None;
    }
    let ready = millis.checked_add(i64::from(rule.cooldown_ms))?;
    uses["416"] = json!({"day":day,"count":count.checked_add(1)?,"ready":ready});
    Some(uses)
}
fn other_state(mut state: Value) -> Value {
    if let Some(root) = state.as_object_mut() {
        root.remove("inventory");
        root.remove("fatigue");
        root.remove("fatigue_potions");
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
    now_ms: u64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let (Some(rule), Some((millis, seconds, day))) = (rule(), valid_clock(now_ms)) else {
        return Ok(None);
    };
    let before = row.state()?;
    if !current_limit(&before)
        || before
            .get("solo_black_diamond")
            .is_some_and(|v| !v.is_null())
        || before.get("gm_room_fatigue").is_some_and(|v| !v.is_null())
        || before["fatigue_day"].as_str() != Some(day.as_str())
        || u32::from(row.level) < rule.min_level
        || u32::from(row.level) > rule.max_level
    {
        return Ok(None);
    }
    let Some(left) = before["fatigue"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
    else {
        return Ok(None);
    };
    if !(0..LIMIT).contains(&left) || u32::try_from(left).ok().is_none_or(|v| v >= rule.below_raw) {
        return Ok(None);
    }
    // The normal command preflight handles daily refresh separately. Admit
    // only a proven already-current ordinary row; never combine this use
    // with a daily refill, quest migration, perk or another entitlement.
    if crate::daily_fatigue::normalize_fatigue(&before, seconds)? != before {
        return Ok(None);
    }
    let Some(receipts) = next_receipt(&before, &day, millis, rule) else {
        return Ok(None);
    };
    let slot = i32::from(request.slot);
    if !((3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(&before)).contains(&slot))
        || crate::tutorial_flags::locked(&before, slot)
        || crate::period_inventory::classify(i64::from(ITEM)) != 0
        || unmapped(&before, false)
        || slot_evidence(&before, slot)
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&before, seconds);
    let mut seen = BTreeSet::new();
    if bag.iter().any(|r| !seen.insert(r.0)) {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|r| r.0 == slot && r.1 == i64::from(ITEM))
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
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, seconds) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, seconds)?;
    if other_state(before.clone()) != other_state(next.clone())
        || next["fatigue"] != before["fatigue"]
        || next["fatigue_potions"] != before["fatigue_potions"]
        || raw != unrelated_rows(&next, slot)
        || crate::daily_fatigue::normalize_fatigue(&next, seconds)? != next
    {
        return Ok(None);
    }
    let mut visible = crate::tutorial_flags::inventory(&next, seconds);
    bag.sort_unstable();
    visible.sort_unstable();
    if visible != bag {
        return Ok(None);
    }
    next["fatigue"] = json!(
        (left + i32::try_from(rule.amount).map_err(|_| StoreError::InvalidRecord)?).min(LIMIT)
    );
    next["fatigue_potions"] = receipts;
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    Ok(Some((candidate, remaining)))
}

pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now_ms: u64,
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
fn denied(request: Request) -> Outcome {
    // Original transport pads the internal Fail(20) to the normalized
    // long C44 request suffix: main-list zero, instance, template.
    let mut fail = vec![0, 20, 0, 0];
    fail.extend(request.instance.to_le_bytes());
    fail.extend(ITEM.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 44, fail)],
    }
}
fn success_packets(
    row: &CharacterRecord,
    request: Request,
    remaining: i64,
    seconds: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let state = row.state()?;
    let item = if remaining == 0 { u32::MAX } else { ITEM };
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
    ack.extend(ITEM.to_le_bytes());
    Ok(vec![
        packet(1, 44, ack),
        packet(0, 14, update),
        packet(
            0,
            36,
            crate::daily_session::fatigue_body(row, seconds).to_vec(),
        ),
    ])
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| context.current && context.legal) else {
        return Ok(denied(request));
    };
    let Some((_, seconds, _)) = valid_clock(context.now_ms) else {
        return Ok(denied(request));
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return Ok(denied(request));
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
        return Ok(denied(request));
    }
    let (planned, remaining) = match plan(&runtime, request, context.now_ms) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(denied(request)),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &planned).and_then(
        |candidate| {
            crate::selection_switch::commit_projection(&snapshot, physical, &candidate, seconds)
        },
    )?;
    let packets = success_packets(&next, request, remaining, seconds)?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(denied(request));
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
    use std::{
        collections::BTreeMap,
        time::{SystemTime, UNIX_EPOCH},
    };
    fn now() -> u64 {
        u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap()
    }
    fn row(level: u8, state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "ordinary-fatigue-unit".into(),
            slot: 0,
            name: "疲劳".into(),
            level,
            job: 0,
            favorite_slot: 0,
            state_json: state.to_string(),
            other: BTreeMap::new(),
        }
    }
    fn state(left: i32, day: &str, quantity: i64, prior: &str, ready: i64) -> Value {
        json!({"inventory":[[65,ITEM,quantity],[66,1107,3]],"personal_cargo_items":[[0,8474,2]],
            "inventory_expansion_stage":0,"gold":7,"cera":0,"fatigue":left,"fatigue_day":day,
            "fatigue_limit":156,"fatigue_potions":{"8132":{"day":prior,"count":1,"ready":ready}}})
    }
    const REQUEST: Request = Request {
        slot: 65,
        instance: 0,
    };
    fn receipt(day: &str, count: i32, ready: i64) -> Value {
        json!({"day":day,"count":count,"ready":ready})
    }
    #[test]
    fn original_416_consumes_one_with_ordinary_current_day_and_exact_receipt() {
        let clock = now();
        let (millis, seconds, day) = valid_clock(clock).unwrap();
        let prior = fatigue_day(FatigueDay::from_unix_seconds(seconds).ordinal() - 1);
        for (left, level, quantity, old, count) in [
            (55, 1, 1, None, 1),
            (105, 1, 2, None, 1),
            (0, 100, 2, None, 1),
            (40, 1, 2, Some(receipt(&day, 2, millis - 1)), 3),
            (20, 1, 2, Some(receipt(&prior, 3, millis - 1)), 1),
            (10, 1, 2, Some(receipt(&day, 1, millis)), 2),
        ] {
            let mut original = state(left, &day, quantity, &prior, millis - 1000);
            if let Some(old) = old {
                original["fatigue_potions"]["416"] = old;
            }
            let selected = row(level, original.clone());
            let (next, remaining) = plan(&selected, REQUEST, clock).unwrap().unwrap();
            let mut expected = original.clone();
            expected["fatigue"] = json!(left + 50);
            expected["fatigue_potions"]["416"] = receipt(&day, count, millis + 1000);
            expected["inventory"] = if quantity == 1 {
                json!([[66, 1107, 3]])
            } else {
                json!([[65, ITEM, quantity - 1], [66, 1107, 3]])
            };
            assert_eq!(remaining, quantity - 1);
            assert_eq!(next.state().unwrap(), expected);
            assert_eq!(selected.state().unwrap(), original);
            assert!(plan(&next, REQUEST, clock).unwrap().is_none());
            let packets = success_packets(&next, REQUEST, remaining, seconds).unwrap();
            assert_eq!(
                packets
                    .iter()
                    .map(|p| (p.class, p.opcode))
                    .collect::<Vec<_>>(),
                vec![(1, 44), (0, 14), (0, 36)]
            );
            assert_eq!(packets[0].body.len(), 12);
            assert_eq!(packets[0].body[8..12], ITEM.to_le_bytes());
            assert_eq!(
                packets[1].body[5..9],
                (if remaining == 0 { u32::MAX } else { ITEM }).to_le_bytes()
            );
            assert_eq!(packets[1].body[9..13], (remaining as u32).to_le_bytes());
            assert_eq!(
                packets[2].body[..2],
                ((156 - left - 50) as u16).to_le_bytes()
            );
            assert_eq!(packets[2].body[2..4], 156u16.to_le_bytes());
        }
    }
    #[test]
    fn original_416_rejects_ineligible_or_opaque_state_without_any_mutation() {
        let clock = now();
        let (millis, seconds, day) = valid_clock(clock).unwrap();
        let ordinal = FatigueDay::from_unix_seconds(seconds).ordinal();
        let prior = fatigue_day(ordinal - 1);
        let future = fatigue_day(ordinal + 1);
        let base = state(0, &day, 2, &prior, millis - 1000);
        let mut cases = Vec::new();
        for (key, value) in [
            ("fatigue", json!(106)),
            ("fatigue", json!(156)),
            ("fatigue", json!(-1)),
            ("fatigue_limit", json!(188)),
            ("fatigue_day", json!(prior)),
            ("fatigue_day", json!(future)),
            ("solo_black_diamond", json!({"extra":32})),
            ("gm_room_fatigue", json!({"extra":1})),
            ("inventory_locks", json!({"65":true})),
            ("adventure_item_expiry", json!({"65":[ITEM,seconds+1]})),
            ("unknown_slot_metadata", json!({"65":{"opaque":1}})),
            ("inventory", json!([[65, 8132, 1]])),
            ("inventory", json!([[65, ITEM, 1], [65, ITEM, 1]])),
            ("fatigue_potions", json!([])),
        ] {
            let mut value_state = base.clone();
            value_state[key] = value;
            cases.push(row(1, value_state));
        }
        for value in [
            receipt(&day, 3, millis - 1),
            receipt(&day, 0, millis + 1),
            receipt(&future, 0, millis - 1),
            receipt(&day, -1, millis - 1),
            receipt("20260230", 1, millis - 1),
            json!({"day":day,"count":0,"ready":"bad"}),
            json!({"day":day,"count":0}),
            json!({"day":day,"count":1,"ready":millis-1,"opaque":1}),
        ] {
            let mut value_state = base.clone();
            value_state["fatigue_potions"]["416"] = value;
            cases.push(row(1, value_state));
        }
        cases.push(row(0, base.clone()));
        cases.push(row(101, base));
        for selected in cases {
            let before = selected.clone();
            assert!(plan(&selected, REQUEST, clock).unwrap().is_none());
            assert_eq!(selected, before);
        }
        let failure = denied(REQUEST);
        assert!(failure.prepared.is_none() && failure.packets.len() == 1);
        let mut expected = vec![0, 20, 0, 0];
        expected.extend(0u32.to_le_bytes());
        expected.extend(ITEM.to_le_bytes());
        assert_eq!(failure.packets[0].body, expected);
    }
    #[test]
    fn ordinary_416_parser_never_selects_another_fatigue_item_or_list() {
        let mut long = [0; 15];
        long[..2].copy_from_slice(&65u16.to_le_bytes());
        long[7..11].copy_from_slice(&ITEM.to_le_bytes());
        assert!(parse(&long).is_some());
        long[2] = 7;
        assert!(parse(&long).is_none());
        long[2] = 0;
        long[7..11].copy_from_slice(&8132u32.to_le_bytes());
        assert!(parse(&long).is_none());
        let mut compact = [0; 10];
        compact[..2].copy_from_slice(&65u16.to_le_bytes());
        compact[6..10].copy_from_slice(&ITEM.to_le_bytes());
        assert!(parse(&compact).is_some());
        compact[6..10].copy_from_slice(&8132u32.to_le_bytes());
        assert!(parse(&compact).is_none());
    }
}
