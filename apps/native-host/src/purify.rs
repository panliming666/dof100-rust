//! Original C204 ordinary, festival purification and aura removal.
use crate::{
    craft::NativeCraftView,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::io::Read;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn rules() -> Result<&'static BTreeMap<i64, i64>, StoreError> {
    type Catalog = Result<BTreeMap<i64, i64>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let rules: BTreeMap<i64, i64> = serde_json::from_str(include_str!(
            "../resources/native-entry/purify-materials.json"
        ))
        .map_err(|_| invalid())?;
        if rules.len() != 63 || rules.values().any(|&count| count != 1) {
            return Err(invalid());
        }
        Ok(rules)
    })
    .as_ref()
    .map_err(|e| *e)
}
/// Source FestivalSupplies.EventOf for every actual 63 materials.
pub fn visible_purify_events(file: Option<&std::path::Path>) -> Result<BTreeSet<u16>, StoreError> {
    Ok(crate::skin_slot_unlock::visible_configured_events(file)?
        .into_iter()
        .filter(|id| matches!(id, 601 | 2557 | 2631 | 2520 | 2370 | 2636 | 615))
        .collect())
}
pub fn event_of(item: i64) -> u16 {
    match item {
        490020767 => 601,
        490022050 => 2557,
        490025100 | 490025101 => 2631,
        490710300 | 490710301 => 2520,
        490025790 => 2370,
        490711036 => 2636,
        490026168 => 615,
        _ => 0,
    }
}
fn target_ranges() -> Result<&'static Vec<(u32, u32)>, StoreError> {
    type Catalog = Result<Vec<(u32, u32)>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut ranges = Vec::new();
        let mut prev = 0u32;
        let mut count = 0u32;
        for line in include_str!("../resources/native-entry/purify-targets.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            for token in line.split_whitespace() {
                let (delta, width) = token.split_once(',').ok_or_else(invalid)?;
                let delta = u32::from_str_radix(delta, 16).map_err(|_| invalid())?;
                let width = u32::from_str_radix(width, 16).map_err(|_| invalid())?;
                if delta == 0 {
                    return Err(invalid());
                }
                let start = prev.checked_add(delta).ok_or_else(invalid)?;
                let end = start.checked_add(width).ok_or_else(invalid)?;
                count = count.checked_add(width + 1).ok_or_else(invalid)?;
                ranges.push((start, end));
                prev = end;
            }
        }
        if count != 50983 || ranges.len() != 6200 {
            return Err(invalid());
        }
        Ok(ranges)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn eligible_target_ids() -> Result<Vec<u32>, StoreError> {
    Ok(target_ranges()?.iter().flat_map(|&(a, b)| a..=b).collect())
}
pub fn eligible_target(item: i64) -> Result<bool, StoreError> {
    let ranges = target_ranges()?;
    let Ok(item) = u32::try_from(item) else {
        return Ok(false);
    };
    let at = ranges.partition_point(|r| r.1 < item);
    Ok(ranges.get(at).is_some_and(|r| r.0 <= item && item <= r.1))
}

// The old ordinary books are independent of the existing event and removal
// modes. Keep the genuine normal-template boundary separate from that table.
fn ordinary_legacy(item: i64) -> bool {
    item > 0 && item < 100_000_000 && event_of(item) == 0
}
fn ordinary_targets() -> Result<&'static Vec<(u32, u32)>, StoreError> {
    static DATA: OnceLock<Result<Vec<(u32, u32)>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/purify-ordinary-targets.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(30457)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != 30456 {
            return Err(invalid());
        }
        let mut rows: Vec<(u32, u32)> = Vec::new();
        let mut count = 0u64;
        for r in raw.chunks_exact(8) {
            let first = u32::from_le_bytes(r[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(r[4..].try_into().map_err(|_| invalid())?);
            if first == 0 || last < first || rows.last().is_some_and(|v| v.1 >= first) {
                return Err(invalid());
            }
            rows.push((first, last));
            count += u64::from(last - first + 1);
        }
        if count != 69778 {
            return Err(invalid());
        }
        Ok(rows)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub(crate) fn ordinary_target(item: i64) -> Result<bool, StoreError> {
    let Ok(id) = u32::try_from(item) else {
        return Ok(false);
    };
    let rows = ordinary_targets()?;
    let at = rows.partition_point(|r| r.1 < id);
    Ok(rows.get(at).is_some_and(|r| id >= r.0 && id <= r.1))
}
#[cfg(test)]
pub(crate) fn ordinary_metadata() -> Result<(Value, usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/purify-ordinary.json"
    ))
    .map_err(|_| invalid())?;
    let material: std::collections::BTreeMap<i64, i64> =
        serde_json::from_value(metadata["Materials"].clone()).map_err(|_| invalid())?;
    let actual = rules()?
        .iter()
        .filter(|(id, _)| ordinary_legacy(**id))
        .map(|(&id, &cost)| (id, cost))
        .collect::<std::collections::BTreeMap<_, _>>();
    if material != actual || material.len() != 11 {
        return Err(invalid());
    }
    let mut hash = Sha256::new();
    let mut count = 0;
    for &(first, last) in ordinary_targets()? {
        for i in first..=last {
            hash.update(i.to_le_bytes());
            count += 1;
        }
    }
    Ok((metadata, count, format!("{:X}", hash.finalize())))
}
fn portable(item: i64) -> bool {
    matches!(item, 490710300 | 490710301)
}
fn removal(item: i64) -> bool {
    matches!(item, 490710301 | 490025101)
}
fn restricted_target(item: i64) -> bool {
    matches!(item, 490710300 | 490710301 | 490025100 | 490025101)
}
fn supply_available(row: &CharacterRecord, item: i64, context: &Context<'_>) -> bool {
    let event = event_of(item);
    event == 0
        || row.level >= 1
            && context.phase == "Town"
            && context.ordinary_channel
            && context.visible_events.contains(&event)
}
pub fn material_range(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    Ok(rules()?.contains_key(&item).then_some((65, 120)))
}
fn allowed(state: &Value, slot: i32, range: (i32, i32)) -> bool {
    let (start, end) = range;
    let stage = state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 3) as i32;
    let end = if matches!(start, 9 | 65 | 121 | 177 | 233) {
        end.min(start + 31 + stage * 8)
    } else {
        end
    };
    (3..=8).contains(&slot) && matches!(start, 9 | 65) || (start..=end).contains(&slot)
}
fn locked(state: &Value, key: &str) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|field| {
            state
                .get(field)
                .filter(|v| !v.is_null())
                .is_some_and(|v| v.as_object().is_none_or(|m| m.contains_key(key)))
        })
}
#[derive(Clone, Copy)]
struct Request {
    target: i32,
    item: i64,
    material: i32,
    material_id: i64,
}
fn request(body: &[u8]) -> Option<Request> {
    if body.len() != 12 {
        return None;
    }
    Some(Request {
        target: i32::from(u16::from_le_bytes([body[0], body[1]])),
        item: i64::from(u32::from_le_bytes(body[2..6].try_into().ok()?)),
        material: i32::from(u16::from_le_bytes([body[6], body[7]])),
        material_id: i64::from(u32::from_le_bytes(body[8..12].try_into().ok()?)),
    })
}
struct Planned {
    row: CharacterRecord,
    remaining: i64,
    kind: u8,
    value: u16,
}
fn plan(
    row: &CharacterRecord,
    req: Request,
    context: &Context<'_>,
) -> Result<Option<Planned>, StoreError> {
    let Some(&cost) = rules()?.get(&req.material_id) else {
        return Ok(None);
    };
    let ordinary = ordinary_legacy(req.material_id);
    let now = context.now;
    if ordinary && (!context.ordinary_channel || !ordinary_target(req.item)?) {
        return Ok(None);
    }
    if !supply_available(row, req.material_id, context)
        || (portable(req.material_id)
            && context
                .portable_ready_at
                .get(&req.material_id)
                .is_some_and(|&ready| ready > context.tick))
        || (restricted_target(req.material_id) && !eligible_target(req.item)?)
        || req.target == req.material
        || req.target < 3
        || req.material < 3
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let original = ordinary.then(|| state.clone());
    let Some(range) = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?
        .known_equipment_range(req.item)
    else {
        return Ok(None);
    };
    if !allowed(&state, req.target, range)
        || !allowed(
            &state,
            req.material,
            material_range(req.material_id)?.ok_or_else(invalid)?,
        )
        || locked(&state, &req.target.to_string())
        || locked(&state, &req.material.to_string())
    {
        return Ok(None);
    }
    let mut inv = crate::tutorial_flags::inventory(&state, now);
    if inv.iter().filter(|i| i.0 == req.target).count() != 1
        || inv.iter().filter(|i| i.0 == req.material).count() != 1
        || !inv
            .iter()
            .any(|i| i.0 == req.target && i.1 == req.item && i.2 == 1)
    {
        return Ok(None);
    }
    let Some(at) = inv
        .iter()
        .position(|i| i.0 == req.material && i.1 == req.material_id && i.2 >= cost)
    else {
        return Ok(None);
    };
    if ordinary && inv.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != inv.len() {
        return Ok(None);
    }
    let craft = NativeCraftView::read(&state)?;
    let Some(old) = craft.states.get(&req.target) else {
        return Ok(None);
    };
    if old.item != req.item || !(129..=132).contains(&old.r#type) || old.growth_until != 0 {
        return Ok(None);
    }
    if ordinary
        && (!(0..=i32::from(u16::MAX)).contains(&old.value)
            || old.privilege_lease != 0
            || old.fusion.is_some()
            || old.purified_soul)
    {
        return Ok(None);
    }
    let kind = if removal(req.material_id) {
        0
    } else {
        (old.r#type & 127) as u8
    };
    let purified_value = if removal(req.material_id) {
        0
    } else {
        old.value
    };
    let remaining = inv[at].2 - cost;
    if remaining == 0 {
        inv.remove(at);
        for name in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            if let Some(raw) = state.get_mut(name).filter(|v| !v.is_null()) {
                let Some(map) = raw.as_object_mut() else {
                    return Ok(None);
                };
                let key = req.material.to_string();
                if map.get(&key).is_some_and(|v| !v.is_null()) {
                    map.shift_remove(&key);
                }
            }
        }
    } else {
        inv[at].2 = remaining;
    }
    let Some(record) = state
        .get_mut("equipment_craft")
        .and_then(|v| v.get_mut(req.target.to_string()))
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    record.insert("Type".into(), serde_json::json!(kind));
    record.insert("Upgrade".into(), serde_json::json!(old.upgrade));
    for (name, value) in [
        ("Forge", i32::from(old.forge)),
        ("Value", purified_value),
        ("Reinforce11", old.reinforce11),
        ("Reinforce12", old.reinforce12),
    ] {
        if value != 0 || record.contains_key(name) {
            record.insert(name.into(), serde_json::json!(value));
        }
    }
    let Some(next) = crate::tutorial_flags::write_received_items(row, state, &inv, now, |_| None)?
    else {
        return Ok(None);
    };
    if let Some(original) = original {
        let checked = next.state()?;
        let expected = crate::craft::CraftState {
            r#type: i32::from(kind),
            ..old.clone()
        };
        let mut actual = crate::tutorial_flags::inventory(&checked, now);
        let mut expected_bag = inv.clone();
        actual.sort_by_key(|v| v.0);
        expected_bag.sort_by_key(|v| v.0);
        if NativeCraftView::read(&checked)?.states.get(&req.target) != Some(&expected)
            || actual != expected_bag
            || checked.get("equipment") != original.get("equipment")
            || crate::ordinary3_pickup::wallet(&checked, "gold")
                != crate::ordinary3_pickup::wallet(&original, "gold")
        {
            return Ok(None);
        }
    }
    Ok(Some(Planned {
        row: next,
        remaining,
        kind,
        value: purified_value as u16,
    }))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub tick: i64,
    pub ordinary_channel: bool,
    pub visible_events: &'a BTreeSet<u16>,
    pub portable_ready_at: &'a BTreeMap<i64, i64>,
}
/// The generic C44 stackable click opens the purification selection form and
/// publishes the unchanged inventory row; the subsequent C204 alone spends it.
pub fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let compact = body.len() == 10;
    let (slot, list, instance, code) = if compact {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            0,
            u32::from_le_bytes(body[2..6].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[6..10].try_into().map_err(|_| invalid())?),
        )
    } else if body.len() >= 15 {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            body[2],
            u32::from_le_bytes(body[3..7].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?),
        )
    } else {
        return Ok(None);
    };
    let reject = || {
        let mut error = vec![0, 20, 0, list];
        error.extend(instance.to_le_bytes());
        error.extend(code.to_le_bytes());
        Some(vec![packet(1, 44, error)])
    };
    let known_code = rules()?.contains_key(&i64::from(code));
    let Some(row) = selected else {
        return Ok(if known_code { reject() } else { None });
    };
    let state = row.state()?;
    let now = context.now;
    let inv = crate::tutorial_flags::inventory(&state, now);
    let actual = inv.iter().find(|i| i.0 == slot && i.2 > 0);
    let catalog = rules()?;
    let known_actual = actual.is_some_and(|i| catalog.contains_key(&i.1));
    if !known_code && !known_actual {
        return Ok(None);
    }
    let Some(actual) = actual else {
        return Ok(reject());
    };
    if !supply_available(row, actual.1, context)
        || (event_of(actual.1) != 0
            && (!allowed(&state, slot, material_range(actual.1)?.ok_or_else(invalid)?)
                || locked(&state, &slot.to_string())))
        || !context.current_owner
        || list != 0
        || !known_actual
        || inv.iter().filter(|i| i.0 == slot).count() != 1
        || code != 0 && i64::from(code) != actual.1
        || compact && (code == 0 || locked(&state, &slot.to_string()))
    {
        return Ok(reject());
    }
    let mut ack = vec![1];
    ack.extend((slot as u16).to_le_bytes());
    ack.push(list);
    ack.extend(instance.to_le_bytes());
    ack.extend((actual.1 as u32).to_le_bytes());
    let max =
        crate::repair_catalog::max_durability(u32::try_from(actual.1).map_err(|_| invalid())?)?;
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, actual.0, actual.1, actual.2, max)?,
        ),
    ]))
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub cooldown_item: Option<i64>,
    before: Option<CharacterRecord>,
    reply: EntryPacket,
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        cooldown_item: None,
        before: None,
        reply: packet(1, 204, vec![0, 20, 0]),
    };
    let Some(row) = selected.filter(|_| context.current_owner && context.phase == "Town") else {
        return Ok(reject());
    };
    let Some(req) = request(body) else {
        return Ok(reject());
    };
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return Ok(reject());
    };
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    let Some(plan) = plan(&runtime, req, context)? else {
        return Ok(reject());
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
        != selected_fixed_revision
    {
        return Ok(reject());
    }
    let before = match crate::selection_switch::source_selected_physical(&snapshot, &runtime) {
        Ok(value) => value,
        Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    if before.state_json != physical.state_json {
        return Ok(reject());
    }
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)?;
    let next = crate::selection_switch::commit_projection(&snapshot, physical, &next, context.now)?;
    let prepared = match store.save_native_world_stage(&snapshot, &next, &snapshot.globals, true) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend((req.material as u16).to_le_bytes());
    ack.extend((plan.remaining as u32).to_le_bytes());
    ack.extend((req.target as u16).to_le_bytes());
    ack.push(plan.kind);
    ack.extend(plan.value.to_le_bytes());
    Ok(Outcome {
        prepared: Some(prepared),
        cooldown_item: portable(req.material_id).then_some(req.material_id),
        before: Some(before),
        reply: packet(1, 204, ack),
    })
}
pub fn publish<E>(
    outcome: Outcome,
    context: &Context<'_>,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    publish(outcome.reply)?;
    let Some(prepared) = outcome.prepared else {
        return Ok(());
    };
    let before = outcome.before.ok_or_else(invalid)?;
    let row = &prepared.character;
    let old_state =
        crate::inventory::runtime_row(&prepared.snapshot, &before, context.now)?.state()?;
    let state = crate::inventory::runtime_row(&prepared.snapshot, row, context.now)?.state()?;
    let old = crate::tutorial_flags::inventory(&old_state, context.now);
    let next = crate::tutorial_flags::inventory(&state, context.now);
    let a = NativeCraftView::read(&old_state)?;
    let b = NativeCraftView::read(&state)?;
    let slots = old
        .iter()
        .chain(&next)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let previous = old.iter().find(|i| i.0 == slot);
        let current = next.iter().find(|i| i.0 == slot);
        if previous == current && !b.changed_from(&a, slot) {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        publish(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, maximum)?,
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod ordinary_tests {
    use super::*;
    #[test]
    fn legacy_ordinary_refuses_invalid_existing_state() {
        assert!(ordinary_legacy(1183));
        assert!(!ordinary_legacy(490710300));
        assert!(ordinary_target(10000).unwrap());
        assert!(ordinary_target(101011020).unwrap());
        assert!(!ordinary_target(400050181).unwrap());
        let mut row=CharacterRecord{id:1,account_id:String::new(),slot:0,name:"fixture".into(),level:100,job:0,
            state_json:serde_json::json!({"inventory":[[9,101011020,1],[65,1183,2]],"equipment_craft":{"9":{"Item":101011020,"Type":129,"Value":70000,"Upgrade":3}}}).to_string(),
            favorite_slot:0,other:Default::default()};
        let events = BTreeSet::new();
        let cooldowns = BTreeMap::new();
        let context = Context {
            current_owner: true,
            phase: "Town",
            now: 1790000000,
            tick: 0,
            ordinary_channel: true,
            visible_events: &events,
            portable_ready_at: &cooldowns,
        };
        let req = Request {
            target: 9,
            item: 101011020,
            material: 65,
            material_id: 1183,
        };
        let before = row.clone();
        assert!(plan(&row, req, &context).unwrap().is_none());
        assert_eq!(row, before);
        row.state_json=serde_json::json!({"inventory":[[9,101011020,1],[65,1183,2]],"equipment_craft":{"9":{"Item":101011020,"Type":129,"Value":12,"Upgrade":3}}}).to_string();
        let planned = plan(&row, req, &context).unwrap().unwrap();
        assert_eq!(planned.kind, 1);
        assert_eq!(planned.value, 12);
        assert_eq!(planned.remaining, 1);
        assert_eq!(
            NativeCraftView::read(&planned.row.state().unwrap())
                .unwrap()
                .states[&9]
                .upgrade,
            3
        );
    }
}
