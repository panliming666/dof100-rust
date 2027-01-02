//! Original C205 amplification books, conversion, random-type and golden books.
//! Production randomness is host-trusted and never supplied by the client.
use crate::{
    craft::{CraftState, NativeCraftView},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
#[path = "amplify_book_request.rs"]
mod book_request;

pub fn valid_book_request(body: &[u8]) -> bool {
    book_request::valid(body)
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn rules() -> Result<&'static BTreeMap<i64, [i32; 4]>, StoreError> {
    type Catalog = Result<BTreeMap<i64, [i32; 4]>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let rules: BTreeMap<i64, [i32; 4]> =
            serde_json::from_str(include_str!("../resources/native-entry/amplify-books.json"))
                .map_err(|_| invalid())?;
        if rules.len() != 152
            || rules.values().filter(|r| r[1] == 6).count() != 1
            || rules.values().any(|r| {
                !matches!(r[0], 0 | 1)
                    || !(1..=6).contains(&r[1])
                    || r[2] != 1
                    || !matches!(r[3], 0 | 99)
            })
        {
            return Err(invalid());
        }
        Ok(rules)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RandomCatalog {
    gold_ids: Vec<i64>,
    type_range: [i64; 2],
    gold_bound: i64,
    special_gold: i64,
    special_bands: Vec<[i64; 2]>,
    regular_bands: Vec<[i64; 2]>,
}
fn random_catalog() -> Result<&'static RandomCatalog, StoreError> {
    static DATA: OnceLock<Result<RandomCatalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: RandomCatalog = serde_json::from_str(include_str!(
            "../resources/native-entry/amplify-random.json"
        ))
        .map_err(|_| invalid())?;
        if data.gold_ids.len() != 5
            || !data.gold_ids.contains(&data.special_gold)
            || data.type_range != [1, 5]
            || data.gold_bound != 100
            || data.gold_ids.windows(2).any(|v| v[0] >= v[1])
        {
            return Err(invalid());
        }
        for bands in [&data.special_bands, &data.regular_bands] {
            if bands.len() != 4
                || bands[0][0] <= 0
                || bands.last().is_none_or(|b| b[0] != data.gold_bound)
                || bands
                    .windows(2)
                    .any(|v| v[0][0] >= v[1][0] || v[0][1] + 1 != v[1][1])
            {
                return Err(invalid());
            }
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn gold_book(item: i64) -> Result<bool, StoreError> {
    Ok(random_catalog()?.gold_ids.binary_search(&item).is_ok())
}
pub fn gold_grade(item: i64, draw: i64) -> Result<i32, StoreError> {
    let data = random_catalog()?;
    if !gold_book(item)? || !(0..data.gold_bound).contains(&draw) {
        return Err(invalid());
    }
    let bands = if item == data.special_gold {
        &data.special_bands
    } else {
        &data.regular_bands
    };
    bands
        .iter()
        .find(|b| draw < b[0])
        .and_then(|v| i32::try_from(v[1]).ok())
        .ok_or_else(invalid)
}
fn known_book(item: i64) -> Result<bool, StoreError> {
    Ok(rules()?.contains_key(&item) || gold_book(item)?)
}
fn book_rule(item: i64, action: u8) -> Result<Option<([i32; 4], bool)>, StoreError> {
    if gold_book(item)? {
        Ok(Some(([i32::from(action), 5, 1, 99], true)))
    } else {
        Ok(rules()?.get(&item).copied().map(|r| (r, false)))
    }
}
pub fn event_of(item: i64) -> u16 {
    match item {
        490020766 | 490020776 => 601,
        490022048 | 490022049 | 490022051 => 2557,
        490025095 | 490025099 => 2631,
        490710302 | 490710306 => 2520,
        490025673 => 4182,
        490025789 => 2370,
        490711034 | 490711035 => 2636,
        490026167 => 615,
        490026186 => 389,
        _ => 0,
    }
}
pub fn visible_book_events(file: Option<&std::path::Path>) -> Result<BTreeSet<u16>, StoreError> {
    Ok(crate::skin_slot_unlock::visible_configured_events(file)?
        .into_iter()
        .filter(|id| {
            matches!(
                id,
                601 | 2557 | 2631 | 2520 | 4182 | 2370 | 2636 | 615 | 389
            )
        })
        .collect())
}
pub fn material_range(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    Ok(known_book(item)?.then_some((65, 120)))
}
type TargetRanges = Vec<(u32, u32, u8)>;
fn target_ranges() -> Result<&'static TargetRanges, StoreError> {
    static DATA: OnceLock<Result<TargetRanges, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut ranges = Vec::new();
        let mut prev = 0u32;
        let mut count = 0u32;
        for line in include_str!("../resources/native-entry/amplify-targets.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            for token in line.split_whitespace() {
                let cells = token
                    .split(',')
                    .map(|x| u32::from_str_radix(x, 16).map_err(|_| invalid()))
                    .collect::<Result<Vec<_>, _>>()?;
                let [delta, width, minimum] = cells[..] else {
                    return Err(invalid());
                };
                if delta == 0 || minimum > 100 {
                    return Err(invalid());
                }
                let start = prev.checked_add(delta).ok_or_else(invalid)?;
                let end = start.checked_add(width).ok_or_else(invalid)?;
                count = count
                    .checked_add(width.checked_add(1).ok_or_else(invalid)?)
                    .ok_or_else(invalid)?;
                ranges.push((start, end, minimum as u8));
                prev = end;
            }
        }
        if count != 36296 || ranges.len() != 5726 {
            return Err(invalid());
        }
        Ok(ranges)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn eligible_targets() -> Result<Vec<(u32, u8)>, StoreError> {
    Ok(target_ranges()?
        .iter()
        .flat_map(|&(a, b, min)| (a..=b).map(move |id| (id, min)))
        .collect())
}
pub(crate) fn eligible(item: i64, level: u8) -> Result<bool, StoreError> {
    let item = crate::starter86::client_template(item);
    let Ok(item) = u32::try_from(item) else {
        return Ok(false);
    };
    let ranges = target_ranges()?;
    let at = ranges.partition_point(|r| r.1 < item);
    Ok(ranges
        .get(at)
        .is_some_and(|r| r.0 <= item && item <= r.1 && level >= r.2))
}
fn supply_available(row: &CharacterRecord, item: i64, context: &Context<'_>) -> bool {
    let event = event_of(item);
    event == 0
        || row.level >= 1
            && context.phase == "Town"
            && context.ordinary_channel
            && context.visible_events.contains(&event)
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
    action: u8,
    target: i32,
    item: i64,
    book: i32,
    book_id: i64,
    choice: u8,
}
fn request(body: &[u8]) -> Option<Request> {
    if !valid_book_request(body) {
        return None;
    }
    Some(Request {
        action: body[0],
        target: i32::from(u16::from_le_bytes([body[1], body[2]])),
        item: crate::starter86::canonical_template(
            i64::from(u32::from_le_bytes(body[3..7].try_into().ok()?)),
        ),
        book: i32::from(u16::from_le_bytes([body[7], body[8]])),
        book_id: i64::from(u32::from_le_bytes(body[9..13].try_into().ok()?)),
        choice: body[13],
    })
}
struct Planned {
    row: CharacterRecord,
    remaining: i64,
    kind: u8,
    value: u16,
    upgrade: i32,
}
fn plan(
    row: &CharacterRecord,
    req: Request,
    context: &Context<'_>,
    random: &mut impl LootRandom,
) -> Result<Option<Planned>, StoreError> {
    let Some((rule, gold)) = book_rule(req.book_id, req.action)? else {
        return Ok(None);
    };
    if i32::from(req.action) != rule[0]
        || !eligible(req.item, row.level)?
        || !(if req.book_id == 490025095 {
            // This source C205 book bypasses the event visibility predicate;
            // it still requires the original ordinary, non-special channel.
            context.ordinary_channel
        } else {
            supply_available(row, req.book_id, context)
        })
        || req.target == req.book
        || req.target < 3
        || req.book < 3
    {
        return Ok(None);
    }
    let now = context.now;
    let mut state = row.state()?;
    let Some(range) = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?
        .known_equipment_range(req.item)
    else {
        return Ok(None);
    };
    if !allowed(&state, req.target, range)
        || !allowed(
            &state,
            req.book,
            material_range(req.book_id)?.ok_or_else(invalid)?,
        )
        || locked(&state, &req.target.to_string())
        || locked(&state, &req.book.to_string())
    {
        return Ok(None);
    }
    let mut inv = crate::tutorial_flags::inventory(&state, now);
    if inv.iter().filter(|i| i.0 == req.target).count() != 1
        || inv.iter().filter(|i| i.0 == req.book).count() != 1
        || !inv
            .iter()
            .any(|i| i.0 == req.target && i.1 == req.item && i.2 == 1)
    {
        return Ok(None);
    }
    let cost = i64::from(rule[2]);
    let Some(at) = inv
        .iter()
        .position(|i| i.0 == req.book && i.1 == req.book_id && i.2 > 0)
    else {
        return Ok(None);
    };
    let craft = NativeCraftView::read(&state)?;
    let old = craft
        .states
        .get(&req.target)
        .cloned()
        .unwrap_or(CraftState {
            item: req.item,
            ..Default::default()
        });
    if old.item != req.item
        || old.growth_until != 0
        || old.upgrade < 0
        || req.action == 2 && !(0..=4).contains(&old.r#type)
        || req.action == 0 && (old.r#type != 0 || !gold && old.upgrade != 0)
        || req.action == 1 && (!(1..=4).contains(&old.r#type) || old.upgrade > rule[3])
    {
        return Ok(None);
    }
    let kind = if rule[1] == 5 {
        i32::from(req.choice)
    } else if rule[1] == 6 {
        let [min, max] = random_catalog()?.type_range;
        let draw = random.draw(DrawKind::NextRange, min, max)?;
        if !(min..max).contains(&draw) {
            return Err(invalid());
        }
        i32::try_from(draw).map_err(|_| invalid())?
    } else {
        rule[1]
    };
    if !(1..=4).contains(&kind)
        || req.action != 2 && kind == old.r#type
        || (1..=4).contains(&rule[1]) && req.choice != 0 && i32::from(req.choice) != kind
    {
        return Ok(None);
    }
    // Source resolves the random type after validating a positive book row,
    // then consumes the exact configured quantity, and only then draws the
    // gold grade. Keep those calls ordered even though every pinned cost is 1.
    if cost <= 0 || inv[at].2 < cost {
        return Ok(None);
    }
    let remaining = inv[at].2 - cost;
    let book = inv.remove(at);
    if remaining > 0 {
        inv.push((book.0, book.1, remaining));
    }
    let upgrade = if gold {
        let max = random_catalog()?.gold_bound;
        gold_grade(req.book_id, random.draw(DrawKind::NextMax, 0, max)?)?
    } else {
        old.upgrade
    };
    if remaining == 0 {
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
                let key = req.book.to_string();
                if map.get(&key).is_some_and(|v| !v.is_null()) {
                    map.shift_remove(&key);
                }
            }
        }
    }
    if state.get("equipment_craft").is_none_or(Value::is_null) {
        state["equipment_craft"] = serde_json::json!({});
    }
    let Some(records) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    let key = req.target.to_string();
    if let Some(record) = records.get_mut(&key).and_then(Value::as_object_mut) {
        record.insert("Type".into(), serde_json::json!(kind));
        record.insert("Upgrade".into(), serde_json::json!(upgrade));
        for (name, value) in [
            ("Forge", i32::from(old.forge)),
            ("Value", old.value),
            ("Reinforce11", old.reinforce11),
            ("Reinforce12", old.reinforce12),
        ] {
            if value != 0 || record.contains_key(name) {
                record.insert(name.into(), serde_json::json!(value));
            }
        }
    } else {
        let next = CraftState {
            r#type: kind,
            upgrade,
            ..old.clone()
        };
        records.insert(key, serde_json::to_value(next).map_err(|_| invalid())?);
    }
    let Some(next) = crate::tutorial_flags::write_received_items(row, state, &inv, now, |_| None)?
    else {
        return Ok(None);
    };
    Ok(Some(Planned {
        row: next,
        remaining,
        kind: kind as u8,
        value: old.value as u16,
        upgrade,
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
    pub ordinary_channel: bool,
    pub visible_events: &'a BTreeSet<u16>,
}
/// The generic C44 stackable click opens the amplification selection form and
/// publishes the unchanged inventory row; the subsequent C205 alone spends it.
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
    let known_code = known_book(i64::from(code))?;
    let Some(row) = selected else {
        return Ok(if known_code { reject() } else { None });
    };
    let state = row.state()?;
    let now = context.now;
    let inv = crate::tutorial_flags::inventory(&state, now);
    let actual = inv.iter().find(|i| i.0 == slot && i.2 > 0);
    let known_actual = actual
        .map(|i| known_book(i.1))
        .transpose()?
        .unwrap_or(false);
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
    execute_with_random(
        store,
        selected,
        body,
        context,
        selected_fixed_revision,
        &mut TrustedLootRandom,
    )
}
pub fn execute_with_random(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    selected_fixed_revision: Option<i64>,
    random: &mut impl LootRandom,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        before: None,
        reply: packet(1, 205, vec![0, 20, 0]),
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
    let Some(plan) = plan(&runtime, req, context, random)? else {
        return Ok(reject());
    };
    // Original random decisions precede the character CAS, even when the
    // same-value source material authority token is stale.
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
    let mut ack = vec![1, req.action];
    ack.extend((req.book as u16).to_le_bytes());
    ack.extend((plan.remaining as u32).to_le_bytes());
    ack.extend((req.target as u16).to_le_bytes());
    ack.push(plan.kind);
    ack.extend(plan.value.to_le_bytes());
    if req.action == 2 {
        ack.push(u8::try_from(plan.upgrade).map_err(|_| invalid())?);
    }
    Ok(Outcome {
        prepared: Some(prepared),
        before: Some(before),
        reply: packet(1, 205, ack),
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
