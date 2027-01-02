//! Original personal-cargo views, preserving stored rows and canonical attributes.
use crate::{
    craft::NativeCraftView,
    repair_catalog::max_durability,
    store::{CharacterRecord, StoreError},
};
use dof100_wire::InventoryRow153;
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// The source catches malformed/non-int stages, then clamps a valid int to 0..16.
pub fn cargo_capacity(state: &Value) -> u16 {
    let stage = state
        .get("personal_cargo_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 16);
    (8 + stage * 16) as u16
}

/// Read the original triples. Capacity, uniqueness and positive amounts are move
/// preconditions, not read-time filters for a legacy cargo snapshot.
pub fn rows(state: &Value, now: i64) -> Result<Vec<(i32, i64, i64)>, StoreError> {
    let Some(items) = state.get("personal_cargo_items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in items {
        let cells = item
            .as_array()
            .filter(|v| v.len() >= 3)
            .ok_or_else(invalid)?;
        let slot = cells[0]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        let item = cells[1].as_i64().ok_or_else(invalid)?;
        if !crate::period_inventory::visible(state, slot, item, true, now) {
            continue;
        }
        let count = cells[2].as_i64().ok_or_else(invalid)?;
        out.push((slot, item, count));
    }
    Ok(out)
}

// The old read-only display dictionaries use Int32.TryParse with
// NumberStyles.Integer: ASCII space/tab/newlines, optional sign, and trailing
// NULs after the entire number. Rust's Unicode trim accepts extra keys that
// the source ignores. Do not use this compatibility parser for mutations.
pub(crate) fn display_slot(raw: &str) -> Option<i32> {
    raw.trim_end_matches('\0')
        .trim_matches([' ', '\t', '\n', '\r', '\u{000b}', '\u{000c}'])
        .parse::<i32>()
        .ok()
}

// GetUnsealed/GetDurability parse their complete maps before selecting cargo
// keys. A malformed numeric value returns the already collected dictionary.
fn integer(value: &Value) -> Result<Option<i32>, ()> {
    if !value.is_number() {
        return Ok(None);
    }
    value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .map(Some)
        .ok_or(())
}
fn seal_values(record: &Value, name: &str, count: usize) -> Result<Option<Vec<i32>>, ()> {
    let Some(values) = record.get(name).and_then(Value::as_array) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for value in values {
        let Some(value) = integer(value)? else {
            return Ok(None);
        };
        out.push(value);
    }
    Ok((out.len() == count).then_some(out))
}
struct Seal {
    count: u8,
    fields: [Vec<i32>; 3],
}
fn seal_at(state: &Value, key: i32) -> Option<Seal> {
    let map = state.get("unsealed")?.as_object()?;
    let mut found = None;
    'records: for (raw, record) in map {
        let Some(slot) = display_slot(raw) else {
            continue;
        };
        if !record.is_object() {
            continue;
        }
        let count = match record.get("count").map(integer).transpose() {
            Ok(v) => v.flatten().unwrap_or(0),
            Err(()) => break,
        };
        if !(1..=3).contains(&count) {
            continue;
        }
        let mut fields = [Vec::new(), Vec::new(), Vec::new()];
        let mut valid = true;
        for (at, name) in ["ids", "w1", "w2"].into_iter().enumerate() {
            match seal_values(record, name, count as usize) {
                Ok(Some(value)) => fields[at] = value,
                Ok(None) => valid = false,
                Err(()) => return found,
            }
        }
        if !valid {
            continue 'records;
        }
        if slot == key {
            found = Some(Seal {
                count: count as u8,
                fields,
            });
        }
    }
    found
}
pub(crate) fn durability_at(state: &Value, key: i32) -> Option<i32> {
    let map = state.get("durability")?.as_object()?;
    let mut found = None;
    for (raw, value) in map {
        let Some(slot) = display_slot(raw) else {
            continue;
        };
        match integer(value) {
            Ok(Some(v)) if v >= 0 && slot == key => found = Some(v),
            Err(()) => break,
            _ => {}
        }
    }
    found
}
pub(crate) fn apply_slot_seal(attributes: &mut [u8; 143], state: &Value, key: i32) -> bool {
    let Some(seal) = seal_at(state, key) else {
        return false;
    };
    use dof100_domain::native_seal_display::{ObservedSealRecord, observe_seal_display};
    attributes[61] = seal.count;
    attributes[72] = 255;
    let mut put = |index: usize, id: u8, first: u8, second: u8| {
        attributes[62 + index] = id;
        attributes[65 + index] = first;
        attributes[68 + index] = second;
    };
    match observe_seal_display(Some(ObservedSealRecord::Recorded {
        count: i32::from(seal.count),
        ids: &seal.fields[0],
        first_weights: &seal.fields[1],
        second_weights: &seal.fields[2],
    })) {
        Ok(Some(display)) => {
            for (index, row) in display.attributes().iter().enumerate() {
                put(index, row.id, row.first_weight, row.second_weight);
            }
        }
        _ => {
            // Source GetUnsealed retains its unchecked Int32-to-byte cast.
            // Typed normal display coverage excludes out-of-byte values,
            // so preserve that original projection without changing state.
            for index in 0..usize::from(seal.count) {
                put(
                    index,
                    seal.fields[0][index] as u8,
                    seal.fields[1][index] as u8,
                    seal.fields[2][index] as u8,
                );
            }
        }
    }
    true
}

/// One UpdateItem14 core with the original cargo attribute remapping and craft.
pub fn core_row(state: &Value, slot: i32, item: i64, count: i64) -> Result<[u8; 153], StoreError> {
    core_row_with_display(state, slot, item, count, false)
}

fn core_row_with_display(
    state: &Value,
    slot: i32,
    item: i64,
    count: i64,
    display: bool,
) -> Result<[u8; 153], StoreError> {
    let canonical = 131072i32.wrapping_add(slot);
    let mut attributes = [0; 143];
    if (0..=65535).contains(&slot) {
        apply_slot_seal(&mut attributes, state, canonical);
    }
    if item > 0 {
        let maximum = max_durability(item as u32)?;
        if maximum > 0 {
            let current = if (0..=65535).contains(&slot) {
                durability_at(state, canonical)
            } else {
                None
            }
            .unwrap_or(i32::from(maximum))
            .min(i32::from(maximum)) as u16;
            attributes[1..3].copy_from_slice(&current.to_le_bytes());
        }
    }
    let mut core = InventoryRow153 {
        slot: slot.clamp(0, 65535) as u16,
        template: crate::starter86::client_template(item).clamp(0, i64::from(u32::MAX)) as u32,
        quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
        attributes,
    }
    .encode();
    let craft = if display {
        NativeCraftView::read_display(state)?
    } else {
        NativeCraftView::read(state)?
    };
    craft.apply_core(&mut core, canonical)?;
    Ok(core)
}

pub fn personal_cargo_body(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut items = rows(&state, now)?;
    items.sort_by_key(|i| i.0);
    let mut body = vec![2];
    body.extend(cargo_capacity(&state).to_le_bytes());
    body.extend((items.len() as u16).to_le_bytes());
    for (slot, item, count) in items {
        body.extend(core_row_with_display(&state, slot, item, count, true)?);
    }
    body.push(0);
    Ok(body)
}

// Restrict mutable ordinary instances to the source-confirmed, free-binding
// catalog shared with the ordinary armor/accessory/weapon inventory paths.
// Read-only cargo views still preserve and display all original rows.
fn ordinary_gear(item: i64) -> bool {
    crate::main_bag_moves::ordinary_gear(item)
}

const PROTOTYPE_VOUCHER: i64 = 10302653;

fn move_range(item: i64) -> Option<i32> {
    if item == PROTOTYPE_VOUCHER {
        Some(65)
    } else if ordinary_gear(item)
        || (crate::campaign86::k_profile() && crate::ordinary_gear_wear::staged_instance(item))
        || crate::main_bag_moves::bare_title(item)
        || crate::main_bag_moves::durable_charm(item)
    {
        Some(9)
    } else {
        plain_range(item)
    }
}

// Source-confirmed ordinary held consumables for personal cargo only.
// No shared pool, acquisition or consumption is enabled by this classifier.
fn ordinary_recovery(item: i64) -> bool {
    matches!(
        item,
        8 | 8474 | 1107 | 1113 | 2660671 | 1110 | 1111 | 1116 | 1117
    )
}

// Independent original held-tool custody only; C44 use/eligibility is not part
// of this normal positional transfer.
fn ordinary_custody_stack(item: i64) -> bool {
    ordinary_recovery(item) || matches!(item, 110 | 68)
}

/// Pinned ordinary non-instance stacks from the source ordinary3 catalog.
fn plain_range(item: i64) -> Option<i32> {
    match item {
        1065 | 6002 | 6004 => Some(65),
        _ if ordinary_custody_stack(item) => Some(65),
        3027 | 3028 | 3030 | 3142 | 3151 | 3156 | 10002610 | 10002617 => Some(121),
        3610 | 3619 => Some(233),
        _ => crate::plain_material_catalog::lookup(item)
            .map(|entry| entry.start)
            .or_else(|| crate::main_bag_moves::growth_stack(item).map(|(start, _)| start)),
    }
}
fn redirect_material(item: i64) -> bool {
    // Source account-cargo policy has [free] for these six material templates.
    // 3610/3619 have no free/account binding and must not redirect.
    matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156)
        || crate::plain_material_catalog::lookup(item).is_some()
}
type ItemStack = (i32, i64, i64);
pub struct PersonalMove {
    pub character: CharacterRecord,
    pub target: i32,
}
fn allowed_bag(state: &Value, item: i64, slot: i32) -> bool {
    let Some(start) = move_range(item) else {
        return false;
    };
    ((start..=start + 31 + crate::tutorial_flags::expansion(state)).contains(&slot)
        || (matches!(start, 9 | 65) && (3..=8).contains(&slot)))
        && !crate::tutorial_flags::locked(state, slot)
}
fn exact_triple(state: &Value, cargo: bool, stack: ItemStack) -> bool {
    let name = if cargo {
        "personal_cargo_items"
    } else {
        "inventory"
    };
    let Some(rows) = state[name].as_array() else {
        return false;
    };
    let mut found = 0;
    for r in rows {
        let Some(a) = r.as_array() else {
            continue;
        };
        if a.first().and_then(Value::as_i64) != Some(i64::from(stack.0)) {
            continue;
        }
        if a.len() != 3 || a[1].as_i64() != Some(stack.1) || a[2].as_i64() != Some(stack.2) {
            return false;
        }
        found += 1;
    }
    found == 1
}
fn slot_evidence(state: &Value, key: i32) -> bool {
    if crate::campaign86::k_profile() {
        return crate::main_bag_moves::growth_slot_evidence(state, key);
    }
    fn same(text: &str, key: i32) -> bool {
        !text.is_empty()
            && text.bytes().all(|b| b.is_ascii_digit())
            && text.parse::<i32>().ok() == Some(key)
    }
    fn nested(value: &Value, key: i32) -> bool {
        match value {
            Value::Object(map) => map.iter().any(|(k, v)| same(k, key) || nested(v, key)),
            Value::Array(rows) => rows.iter().any(|r| nested(r, key)),
            _ => {
                value.as_i64() == Some(i64::from(key))
                    || value.as_str().is_some_and(|s| same(s, key))
            }
        }
    }
    state.as_object().is_none_or(|root| {
        root.iter().any(|(name, value)| {
            !matches!(
                name.as_str(),
                "inventory"
                    | "personal_cargo_items"
                    | "skills"
                    | "equipment"
                    | "avatar_inventory"
                    | "talisman_inventory"
                    | "pet_inventory"
                    | "accepted_quests"
                    | "completed_quests"
            ) && (same(name, key) || (value.is_array() || value.is_object()) && nested(value, key))
        })
    })
}
fn unmapped(state: &Value, cargo: bool) -> bool {
    state.as_object().is_none_or(|root| {
        root.keys().any(|name| {
            if matches!(
                name.as_str(),
                "inventory"
                    | "inventory_expansion_stage"
                    | "inventory_locks"
                    | "personal_cargo_items"
                    | "personal_cargo_expansion_stage"
                    | "avatar_inventory"
                    | "talisman_inventory"
                    | "pet_inventory"
            ) || crate::account_cargo::stamp_fields().contains(&name.as_str())
            {
                return false;
            }
            let name = name.to_ascii_lowercase();
            name.contains("unknown_slot")
                || name.ends_with("_slot_metadata")
                || (cargo && name.contains("personal_cargo"))
                || (!cargo && (name.starts_with("inventory_") || name.starts_with("bag_")))
        })
    })
}
fn redirect_safe(state: &Value, cargo: bool, stack: ItemStack) -> bool {
    let key = if cargo { 131072 + stack.0 } else { stack.0 };
    redirect_material(stack.1)
        && stack.2 > 0
        && stack.2
            <= crate::plain_material_catalog::lookup(stack.1)
                .map_or(i64::from(i32::MAX), |entry| entry.capacity)
        && (cargo || allowed_bag(state, stack.1, stack.0))
        && !unmapped(state, cargo)
        && !crate::tutorial_flags::locked(state, key)
        && exact_triple(state, cargo, stack)
        && !slot_evidence(state, key)
}
fn cargo_rows_write(state: &mut Value, rows: &[ItemStack], now: i64) -> Result<(), StoreError> {
    use crate::period_inventory as periods;
    let mut ordered = rows.to_vec();
    ordered.sort_by_key(|r| r.0);
    state["personal_cargo_items"] = serde_json::json!(ordered);
    let calendar = periods::calendar(now);
    for (flag, key, stamp) in [
        (
            periods::SPIRIT,
            "spirit_stone_cargo_week",
            calendar.thursday.as_str(),
        ),
        (
            periods::RAID,
            "raid_ticket_cargo_week",
            calendar.saturday.as_str(),
        ),
        (periods::DAILY, "pc_room_cargo_day", calendar.day.as_str()),
        (
            periods::SPECIAL,
            "special_item_cargo_week",
            calendar.thursday.as_str(),
        ),
        (
            periods::MONDAY,
            "monday_shop_cargo_week",
            calendar.monday.as_str(),
        ),
        (
            periods::MONTHLY,
            "cash_item_cargo_month",
            calendar.month.as_str(),
        ),
    ] {
        if rows.iter().any(|r| periods::classify(r.1) & flag != 0) {
            state[key] = serde_json::json!(stamp);
        } else {
            state.as_object_mut().ok_or_else(invalid)?.remove(key);
        }
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub struct PersonalRequest {
    pub source: u8,
    pub source_slot: u16,
    pub destination: u8,
    pub target: u16,
    pub count: u32,
    pub item: u32,
}
pub fn parse_personal_request(body: &[u8]) -> Option<PersonalRequest> {
    if body.len() != 28 {
        return None;
    }
    let from = body[0];
    let to = body[11];
    if from != 2 && to != 2 {
        return None;
    }
    let alias = |list| if matches!(list, 36 | 37) { 0 } else { list };
    let slot = |list, slot: u16| {
        if list == 36 && (354..=358).contains(&slot) {
            slot + 9
        } else {
            slot
        }
    };
    Some(PersonalRequest {
        source: alias(from),
        source_slot: slot(from, u16::from_le_bytes(body[1..3].try_into().ok()?)),
        destination: alias(to),
        target: slot(to, u16::from_le_bytes(body[12..14].try_into().ok()?)),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
        item: u32::from_le_bytes(body[3..7].try_into().ok()?),
    })
}
// The source ClearBagPosition preserves bare legacy worn seal/durability
// at the canonical worn key when filling a previously empty bag slot.
pub(crate) fn gear_positions_known(state: &Value, from: i32, to: i32, item: i64) -> bool {
    let mut opaque = state.clone();
    let Some(root) = opaque.as_object_mut() else {
        return false;
    };
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
    ] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return false;
        }
        root.shift_remove(name);
    }
    if unmapped(state, false)
        || unmapped(state, true)
        || slot_evidence(&opaque, from)
        || slot_evidence(&opaque, to)
    {
        return false;
    }
    let from = from.to_string();
    let to = to.to_string();
    if state["adventure_item_expiry"]
        .get(&from)
        .is_some_and(|v| !v.is_null())
        || state["adventure_item_expiry"]
            .get(&to)
            .is_some_and(|v| !v.is_null())
    {
        return false;
    }
    if let Some(craft) = state["equipment_craft"].get(&from).filter(|v| !v.is_null()) {
        if craft["Item"].as_i64() != Some(item)
            || crate::ordinary_gear_wear::unsupported_options(craft)
            || craft
                .get("GrowthUntil")
                .is_some_and(|v| !v.is_null() && v.as_i64().is_none_or(|n| n > 0))
        {
            return false;
        }
    }
    // Source clears a compatible legacy record when placing into a vacant
    // cell; do not clear an unidentified or complex record.
    if let Some(craft) = state["equipment_craft"].get(&to).filter(|v| !v.is_null()) {
        if craft["Item"].as_i64() != Some(item)
            || crate::ordinary_gear_wear::unsupported_options(craft)
            || craft
                .get("GrowthUntil")
                .is_some_and(|v| !v.is_null() && v.as_i64().is_none_or(|n| n > 0))
        {
            return false;
        }
    }
    if let Some(change) = state["change_ability"].get(&to).filter(|v| !v.is_null())
        && !change
            .as_array()
            .is_some_and(|v| v.len() == 2 && v[0].as_i64() == Some(item) && v[1].as_i64().is_some())
    {
        return false;
    }
    true
}
pub(crate) fn move_gear_attributes(
    state: &Value,
    next: &mut Value,
    from: i32,
    to: i32,
    now: i64,
) -> bool {
    let from = from.to_string();
    let target = to.to_string();
    let worn_key = (65536 + to).to_string();
    let worn = ((0..=25).contains(&to) || to == 32)
        && state
            .get("equipment")
            .and_then(Value::as_array)
            .is_some_and(|rows| {
                rows.iter().any(|row| {
                    let Some(values) = row.as_array() else {
                        return false;
                    };
                    let values = values.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
                    values.len() == 2
                        && values[0] == i64::from(to)
                        && values[1] > 0
                        && !crate::craft::growth_expired(state, 65536 + to, values[1], now)
                })
            });
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(map) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = map.as_object_mut() else {
            return false;
        };
        if map.get(&target).is_some_and(|v| !v.is_null()) {
            let old = map.shift_remove(&target).expect("target checked");
            if worn
                && matches!(name, "unsealed" | "durability")
                && map.get(&worn_key).is_none_or(Value::is_null)
            {
                map.insert(worn_key.clone(), old);
            }
        }
        if let Some(value) = map.shift_remove(&from).filter(|v| !v.is_null()) {
            map.insert(target.clone(), value);
        }
    }
    true
}

// Source MoveAdventureTimes reads the original expiry, not a newly stamped
// bag slot. A legacy two-copy prototype can split one item even though new
// grants have capacity 1. Both surviving copies retain the exact old
// deadline, and an unstamped old copy remains unstamped.
fn move_prototype_expiry(state: &Value, next: &mut Value, from: i32, to: i32, split: bool) -> bool {
    const KEY: &str = "adventure_item_expiry";
    if state.get(KEY).is_none() && next.get(KEY).is_none() {
        return true;
    }
    let from = from.to_string();
    let target = to.to_string();
    let old = state
        .get(KEY)
        .and_then(Value::as_object)
        .and_then(|map| map.get(&from))
        .filter(|v| !v.is_null())
        .cloned();
    if next.get(KEY).is_none_or(Value::is_null) {
        next[KEY] = serde_json::json!({});
    }
    let Some(map) = next[KEY].as_object_mut() else {
        return false;
    };
    map.remove(&from);
    if let Some(old) = old {
        if !old.as_array().is_some_and(|v| {
            v.len() == 2
                && v[0].as_i64() == Some(PROTOTYPE_VOUCHER)
                && v[1].as_i64().is_some_and(|end| end > 0)
        }) {
            return false;
        }
        if split {
            map.insert(from, old.clone());
        }
        map.insert(target, old);
    } else {
        map.remove(&target);
    }
    if map.is_empty() {
        next.as_object_mut().expect("object").remove(KEY);
    }
    true
}

pub fn plan_plain_move(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    request: PersonalRequest,
    now: i64,
) -> Result<Option<PersonalMove>, StoreError> {
    use std::collections::BTreeSet;
    let deposit = request.source == 0 && request.destination == 2;
    if !(deposit || request.source == 2 && request.destination == 0) {
        return Ok(None);
    }
    let item = i64::from(request.item);
    let Some(start) = move_range(item) else {
        return Ok(None);
    };
    let gear = start == 9;
    let title = crate::main_bag_moves::bare_title(item);
    let charm = crate::main_bag_moves::durable_charm(item);
    if (title || charm) && crate::period_inventory::classify(item) != 0 {
        return Ok(None);
    }
    let prototype = item == PROTOTYPE_VOUCHER;
    let count = i64::from(request.count);
    let growth = crate::main_bag_moves::growth_stack(item);
    let cap = if gear || prototype {
        1
    } else if let Some((_, cap)) = growth {
        cap
    } else if matches!(item, 10002610 | 10002617) {
        // Source-pinned finite stacks, with no plain-material redirection.
        1000
    } else {
        crate::plain_material_catalog::lookup(item)
            .map_or(i64::from(i32::MAX), |entry| entry.capacity)
    };
    if !(1..=cap).contains(&count) {
        return Ok(None);
    }
    let mut state = crate::selection_switch::commit_view(snapshot, row)?;
    let pinned =
        deposit && crate::bag_protection::take_drag_pin(&mut state, request.source_slot, item);
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let mut cargo = rows(&state, now)?;
    let source_slot = i32::from(request.source_slot);
    let cargo_end = i32::from(cargo_capacity(&state)) - 1;
    let (source, target) = if deposit {
        (&mut bag, &mut cargo)
    } else {
        (&mut cargo, &mut bag)
    };
    if source.iter().filter(|r| r.0 == source_slot).count() != 1
        || target.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != target.len()
    {
        return Ok(None);
    }
    let from = source
        .iter()
        .find(|r| r.0 == source_slot)
        .copied()
        .ok_or_else(invalid)?;
    if from.1 != item
        || from.2 < count
        || (gear && from.2 != 1)
        || crate::tutorial_flags::locked(
            &state,
            if deposit {
                source_slot
            } else {
                131072 + source_slot
            },
        )
        || (deposit && (source_slot < 3 || (177..=232).contains(&source_slot)))
        || (!deposit && !(0..=cargo_end).contains(&source_slot))
    {
        return Ok(None);
    }
    let from_key = if deposit {
        source_slot
    } else {
        131072 + source_slot
    };
    let recovery = growth.is_some() || ordinary_custody_stack(item);
    let newly_cataloged = recovery
        || (crate::plain_material_catalog::lookup(item).is_some()
            && !matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156));
    if recovery
        && (crate::period_inventory::classify(item) != 0
            || (deposit && !allowed_bag(&state, item, source_slot)))
    {
        return Ok(None);
    }
    // Only ordinary, exact rows with no unknown positional metadata are
    // broadened by the generated catalog. Leave ambiguous old data intact.
    if newly_cataloged
        && (from.2 > cap
            || !exact_triple(&state, !deposit, from)
            || unmapped(&state, !deposit)
            || unmapped(&state, deposit)
            || slot_evidence(&state, from_key))
    {
        return Ok(None);
    }
    if gear
        && (!exact_triple(&state, !deposit, from)
            || (deposit && !allowed_bag(&state, item, source_slot)))
    {
        return Ok(None);
    }
    if gear
        && (state
            .get("adventure_item_expiry")
            .and_then(|v| v.get(from_key.to_string()))
            .is_some()
            || state
                .get("equipment_craft")
                .and_then(|v| v.get(from_key.to_string()))
                .is_some_and(|v| {
                    v.get("Item").and_then(Value::as_i64) == Some(item)
                        && v.get("GrowthUntil")
                            .and_then(Value::as_i64)
                            .is_some_and(|end| end > 0)
                }))
    {
        return Ok(None);
    }
    if prototype && deposit && !allowed_bag(&state, item, source_slot) {
        return Ok(None);
    }
    let allowed = |slot| {
        if deposit {
            (0..=cargo_end).contains(&slot) && !crate::tutorial_flags::locked(&state, 131072 + slot)
        } else {
            allowed_bag(&state, item, slot)
        }
    };
    let mut target_slot = i32::from(request.target);
    if request.target == u16::MAX {
        if let Some(r) = target
            .iter()
            .find(|r| !gear && r.1 == item && r.2 <= cap - count && allowed(r.0))
        {
            target_slot = r.0;
        } else {
            let used = target.iter().map(|r| r.0).collect::<BTreeSet<_>>();
            let (first, last) = if deposit {
                (0, cargo_end)
            } else {
                (start, start + 31 + crate::tutorial_flags::expansion(&state))
            };
            target_slot = (first..=last)
                .chain((3..=8).filter(|_| !deposit && start == 65))
                .find(|slot| !used.contains(slot) && allowed(*slot))
                .unwrap_or(-1);
        }
    } else if !deposit
        && !gear
        && allowed(target_slot)
        && !target.iter().any(|r| r.0 == target_slot)
        && redirect_safe(&state, true, from)
        && !unmapped(&state, false)
        && !slot_evidence(&state, target_slot)
        && state["inventory"].as_array().is_some_and(|rows| {
            !rows
                .iter()
                .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(target_slot)))
        })
    {
        target_slot = target
            .iter()
            .filter(|r| {
                r.1 == item
                    && r.2 <= cap - count
                    && allowed(r.0)
                    && redirect_safe(&state, false, **r)
            })
            .map(|r| r.0)
            .min()
            .unwrap_or(target_slot);
    }
    if !allowed(target_slot) {
        return Ok(None);
    }
    let old = target.iter().find(|r| r.0 == target_slot).copied();
    if old.is_some_and(|r| gear || r.1 != item || r.2 > cap - count) {
        return Ok(None);
    }
    let to_key = if deposit {
        131072 + target_slot
    } else {
        target_slot
    };
    if title && !crate::main_bag_moves::bare_title_positions_clean(&state, &[from_key, to_key]) {
        return Ok(None);
    }
    if charm
        && !crate::main_bag_moves::durable_charm_positions_clean(
            &state,
            &[(from_key, item), (to_key, 0)],
        )
    {
        return Ok(None);
    }
    if gear {
        // A visible empty slot can still hold an expired legacy raw row;
        // preserve its historical data instead of overwriting it.
        let raw = if deposit {
            "personal_cargo_items"
        } else {
            "inventory"
        };
        if state.get(raw).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_array().is_none_or(|rows| {
                rows.iter()
                    .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(target_slot)))
            })
        }) || !gear_positions_known(&state, from_key, to_key, item)
        {
            return Ok(None);
        }
    }
    if newly_cataloged {
        let clean_target = old.map_or_else(
            || match state.get(if deposit {
                "personal_cargo_items"
            } else {
                "inventory"
            }) {
                None | Some(Value::Null) => true,
                Some(value) => value.as_array().is_some_and(|rows| {
                    !rows
                        .iter()
                        .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(target_slot)))
                }),
            },
            |stack| exact_triple(&state, deposit, stack),
        );
        if !clean_target || slot_evidence(&state, to_key) {
            return Ok(None);
        }
    }
    source.retain(|r| r.0 != source_slot);
    if from.2 > count {
        source.push((source_slot, item, from.2 - count));
        if pinned {
            crate::bag_protection::put_drag_pin(&mut state, request.source_slot, item);
        }
    }
    let final_count = old.map_or(0, |r| r.2) + count;
    target.retain(|r| r.0 != target_slot);
    target.push((target_slot, item, final_count));
    // WithInventory always re-stamps source-visible bag; plain moves do not
    // call equipment/dated-item attribute transfer branches.
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    cargo_rows_write(&mut next, &cargo, now)?;
    if gear && !move_gear_attributes(&state, &mut next, from_key, to_key, now) {
        return Ok(None);
    }
    if prototype {
        let bag_slot = if deposit { source_slot } else { target_slot };
        let split = from.2 > count && old.is_none() && allowed_bag(&state, item, bag_slot);
        if !move_prototype_expiry(&state, &mut next, from_key, to_key, split) {
            return Ok(None);
        }
        let mut actual_bag = crate::tutorial_flags::inventory(&next, now);
        let mut actual_cargo = rows(&next, now)?;
        bag.sort_unstable();
        cargo.sort_unstable();
        actual_bag.sort_unstable();
        actual_cargo.sort_unstable();
        if actual_bag != bag || actual_cargo != cargo {
            return Ok(None);
        }
    }
    if title {
        let (bag_slot, cargo_slot) = if deposit {
            (source_slot, target_slot)
        } else {
            (target_slot, source_slot)
        };
        if !crate::main_bag_moves::bare_title_unchanged(&state, &next, &[bag_slot], &[cargo_slot]) {
            return Ok(None);
        }
    }
    if charm {
        let (bag_slot, cargo_slot) = if deposit {
            (source_slot, target_slot)
        } else {
            (target_slot, source_slot)
        };
        if !crate::main_bag_moves::durable_charm_unchanged(
            &state,
            &next,
            &[bag_slot],
            &[cargo_slot],
            &[(from_key, to_key)],
        ) {
            return Ok(None);
        }
        let mut actual_bag = crate::tutorial_flags::inventory(&next, now);
        let mut actual_cargo = rows(&next, now)?;
        bag.sort_unstable();
        cargo.sort_unstable();
        actual_bag.sort_unstable();
        actual_cargo.sort_unstable();
        if actual_bag != bag || actual_cargo != cargo {
            return Ok(None);
        }
    }
    if growth.is_some() {
        // Validate the persisted projections, including any rebucketing of
        // legacy stacks. Never commit a transfer with lost or duplicated rows.
        let mut actual_bag = crate::tutorial_flags::inventory(&next, now);
        let mut actual_cargo = rows(&next, now)?;
        bag.sort_unstable();
        cargo.sort_unstable();
        actual_bag.sort_unstable();
        actual_cargo.sort_unstable();
        if actual_bag != bag || actual_cargo != cargo {
            return Ok(None);
        }
    }
    let character = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    Ok(Some(PersonalMove {
        character,
        target: target_slot,
    }))
}
pub struct PersonalMoveResult {
    pub prepared: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<crate::town_entry::EntryPacket>,
}
/// Source-aware requested paths retain a committed prefix when a later getter
/// fails. The historical execute APIs still return the same error as before.
pub struct RequestedMoveResult {
    pub prepared: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<crate::town_entry::EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
pub(crate) fn legacy_move_result(
    result: Result<Option<RequestedMoveResult>, StoreError>,
) -> Result<Option<PersonalMoveResult>, StoreError> {
    result?
        .map(|result| {
            if let Some(error) = result.publication_failure {
                return Err(error);
            }
            Ok(PersonalMoveResult {
                prepared: result.prepared,
                packets: result.packets,
            })
        })
        .transpose()
}
pub fn execute_plain_move(
    store: &crate::store::NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    request: PersonalRequest,
    now: i64,
) -> Result<Option<PersonalMoveResult>, StoreError> {
    legacy_move_result(execute_with_authority(
        store, selected, phase, request, now, None,
    ))
}
pub fn execute_requested(
    store: &crate::store::NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    phase: &str,
    request: PersonalRequest,
    now: i64,
) -> Result<Option<RequestedMoveResult>, StoreError> {
    execute_with_authority(store, selected, phase, request, now, Some(requested))
}
fn execute_with_authority(
    store: &crate::store::NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    request: PersonalRequest,
    now: i64,
    authority: Option<Option<&crate::selection_session::RequestedRoster>>,
) -> Result<Option<RequestedMoveResult>, StoreError> {
    use crate::town_entry::EntryPacket;
    let packet = |class, opcode, body| EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    };
    let mut fail = vec![0];
    fail.extend(2u16.to_le_bytes());
    fail.push(request.source);
    fail.push(request.destination);
    fail.extend(request.item.to_le_bytes());
    let reject = || RequestedMoveResult {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
        publication_failure: None,
    };
    if phase != "Town" || selected.is_none() {
        return Ok(Some(reject()));
    }
    if move_range(i64::from(request.item)).is_none() {
        // The client waits for one C19 result before accepting another drag.
        return Ok(crate::campaign86::k_profile().then(reject));
    }
    let selected = selected.expect("checked");
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(Some(reject()));
    };
    let fresh_row = row;
    let authorized_row = if let Some(Some(requested)) = authority {
        crate::myth_light_fd72::authorized_physical(&snapshot, selected, requested)?
    } else {
        None
    };
    let source_authorized = authority.is_some() && authorized_row.is_some();
    let row = authorized_row.as_ref().unwrap_or(row);
    let plan = if source_authorized || authority.is_none() && row == selected {
        plan_plain_move(&snapshot, row, request, now)?
    } else {
        None
    };
    let Some(plan) = plan else {
        let row = if authority.is_some() { fresh_row } else { row };
        let mut rejected = reject();
        // Source only resyncs a real, legal oversized deposit; never saves the
        // smaller hypothetical transfer and never broadens plain rejection.
        if request.source == 0
            && request.destination == 2
            && (3..=288).contains(&request.source_slot)
            && request.count > 0
            && plain_range(i64::from(request.item)).is_some()
        {
            let state = row.state()?;
            let from = i32::from(request.source_slot);
            let item = i64::from(request.item);
            if allowed_bag(&state, item, from) {
                let current = crate::tutorial_flags::inventory(&state, now);
                if current.iter().filter(|r| r.0 == from).count() == 1
                    && let Some(r) = current.iter().find(|r| {
                        r.0 == from && r.1 == item && r.2 > 0 && r.2 < i64::from(request.count)
                    })
                    && plan_plain_move(
                        &snapshot,
                        row,
                        PersonalRequest {
                            count: r.2 as u32,
                            ..request
                        },
                        now,
                    )?
                    .is_some()
                {
                    rejected.prepared = Some(crate::store::PreparedSessionCommand {
                        snapshot: snapshot.clone(),
                        character: row.clone(),
                        packets: Vec::new(),
                    });
                    rejected.publication_failure = (|| {
                        rejected.packets.push(packet(
                            0,
                            13,
                            crate::inventory::main_bag_body(&snapshot, row, now)?,
                        ));
                        rejected
                            .packets
                            .push(packet(0, 13, personal_cargo_body(row, now)?));
                        Ok::<(), StoreError>(())
                    })()
                    .err();
                }
            }
        }
        return Ok(Some(rejected));
    };
    let mut candidate = plan.character;
    if authority.is_some() {
        candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    }
    let prepared =
        match store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true) {
            Ok(saved) => saved,
            Err(StoreError::CommitOutcomeUnknown) if authority.is_some() => {
                return Err(StoreError::CommitOutcomeUnknown);
            }
            Err(_) => return Ok(Some(reject())),
        };
    let mut ack = vec![1, request.source];
    ack.extend(request.source_slot.to_le_bytes());
    ack.extend(request.count.to_le_bytes());
    ack.push(request.destination);
    ack.extend((plan.target as u16).to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    let publication_failure = (|| {
        packets.push(packet(
            0,
            13,
            crate::inventory::main_bag_body(&prepared.snapshot, &prepared.character, now)?,
        ));
        packets.push(packet(
            0,
            13,
            personal_cargo_body(&prepared.character, now)?,
        ));
        packets.extend(crate::bag_protection::cargo_pins(&prepared.character, now)?);
        if request.source == 0 {
            crate::bag_protection::publish_drag_pins(
                &mut packets,
                row,
                &prepared.character,
                &[request.source_slot],
            )?;
        }
        if redirect_material(i64::from(request.item)) {
            let visible =
                crate::inventory::runtime_row(&prepared.snapshot, &prepared.character, now)?;
            let view = crate::quest_progress::NativeQuestProgressView::new(
                &visible,
                crate::quests::NativeQuestCatalog::pinned()?,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                now,
            )?
            .active561()?;
            if view.get(..4) != Some(0u32.to_le_bytes().as_slice()) {
                packets.push(packet(0, 561, view));
            }
        }
        Ok::<(), StoreError>(())
    })()
    .err();
    Ok(Some(RequestedMoveResult {
        prepared: Some(prepared),
        packets,
        publication_failure,
    }))
}

#[cfg(test)]
mod source_display_slot_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn original_display_slot_aliases_and_prefix_are_source_exact() {
        for accepted in ["13", " \t+13\r\n", "13\0", "13\0\0", "13 \0"] {
            assert_eq!(display_slot(accepted), Some(13));
        }
        for rejected in [
            "13\u{00a0}",
            "\u{00a0}13",
            "13\u{2003}",
            "13\u{200b}",
            "13\u{3000}",
            "\x0013",
            "13\0 ",
            "1\x003",
            "13\0x",
            "2147483648",
        ] {
            assert_eq!(display_slot(rejected), None);
        }
        assert_eq!(display_slot("-13"), Some(-13));
        let state = json!({
            "durability": {
                "13": 4,
                "13\u{00a0}": 2147483648i64,
                " +13\0": 0,
                "13\0 ": 6,
                "14": 7,
                "15": 2147483648i64,
                "16": 8
            },
            "unsealed": {
                "13": {"count": 1, "ids": [1], "w1": [2], "w2": [3]},
                "13\u{00a0}": {"count": 2147483648i64},
                " +13\0": {"count": 1, "ids": [4], "w1": [5], "w2": [6]},
                "13\0 ": {"count": 1, "ids": [7], "w1": [8], "w2": [9]},
                "14": {"count": 1, "ids": [8], "w1": [9], "w2": [10]},
                "15": {"count": 2147483648i64},
                "16": {"count": 1, "ids": [11], "w1": [12], "w2": [13]}
            }
        });
        let original = state.clone();
        assert_eq!(durability_at(&state, 13), Some(0));
        assert_eq!(durability_at(&state, 14), Some(7));
        assert_eq!(durability_at(&state, 16), None);
        let mut attributes = [0; 143];
        assert!(apply_slot_seal(&mut attributes, &state, 13));
        assert_eq!(
            (
                attributes[61],
                attributes[62],
                attributes[65],
                attributes[68]
            ),
            (1, 4, 5, 6)
        );
        assert!(seal_at(&state, 14).is_some());
        assert!(seal_at(&state, 16).is_none());
        assert_eq!(state, original);
    }
}

#[cfg(test)]
mod source_auto_withdraw_tests {
    use super::*;
    use crate::store::{AccountRecord, NativeAccountSnapshot};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn fixture(start: i32, end: i32, filler: i64, held: i64) -> NativeAccountSnapshot {
        let owner = "withdraw-scope-fixture".to_owned();
        NativeAccountSnapshot {
            revision: 1,
            account: AccountRecord {
                id: owner.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            globals: json!({
                "AccountFixedMaterials": {
                    (owner.clone()): {"Version": 1, "Revision": 0, "Counts": [0,0,0,0,0,0,0,0,0,0,0,0]}
                }
            }),
            characters: vec![CharacterRecord {
                id: 1,
                account_id: owner,
                slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 0,
                favorite_slot: 0,
                state_json: json!({
                    "inventory_expansion_stage": 0,
                    "personal_cargo_expansion_stage": 0,
                    "inventory": (start..=end).map(|slot| json!([slot, filler, 1])).collect::<Vec<_>>(),
                    "personal_cargo_items": [[0, held, 1]]
                }).to_string(),
                other: BTreeMap::new(),
            }],
        }
    }

    #[test]
    fn held_standalone_cargo_tools_personal_custody_preserves_original_stacks() {
        for item in [110, 68] {
            assert!(ordinary_custody_stack(i64::from(item)));
            assert!(!ordinary_recovery(i64::from(item)));
            existing_ordinary_personal_move_case(item);
        }
    }

    #[test]
    fn held_durable_charms_personal_custody_preserves_original_durability_fields() {
        let now = 1_800_000_000;
        for item in crate::main_bag_moves::DURABLE_CHARM_IDS {
            assert_eq!(move_range(item), Some(9));
            assert!(!ordinary_gear(item));
            let mut snapshot = fixture(9, 11, item, item);
            let mut original_state = snapshot.characters[0].state().unwrap();
            original_state["personal_cargo_items"] = json!([[7, item, 1]]);
            original_state["durability"] = json!({"9":0,"10":37,"131079":65});
            snapshot.characters[0].state_json = original_state.to_string();
            let original = snapshot.clone();
            for (bag_slot, cargo_slot, expected) in [(9u16, 0u16, 0u16), (10, 1, 37), (11, 2, 100)]
            {
                let deposit = PersonalRequest {
                    source: 0,
                    source_slot: bag_slot,
                    destination: 2,
                    target: cargo_slot,
                    count: 1,
                    item: item as u32,
                };
                let moved = plan_plain_move(&snapshot, &snapshot.characters[0], deposit, now)
                    .unwrap()
                    .unwrap();
                assert_eq!(moved.target, i32::from(cargo_slot));
                let state = moved.character.state().unwrap();
                assert!(
                    !state["durability"]
                        .as_object()
                        .unwrap()
                        .contains_key(&bag_slot.to_string())
                );
                let cargo_key = (131072 + i32::from(cargo_slot)).to_string();
                if expected == 100 {
                    assert!(
                        !state["durability"]
                            .as_object()
                            .unwrap()
                            .contains_key(&cargo_key)
                    );
                } else {
                    assert_eq!(state["durability"][&cargo_key], json!(expected));
                }
                let core =
                    core_row_with_display(&state, i32::from(cargo_slot), item, 1, true).unwrap();
                assert_eq!(
                    u16::from_le_bytes(core[11..13].try_into().unwrap()),
                    expected
                );
                assert_eq!(state["durability"]["131079"], 65);
                snapshot.characters[0] = moved.character;
            }
            for (bag_slot, cargo_slot, expected) in [(9u16, 0u16, 0u16), (10, 1, 37), (11, 2, 100)]
            {
                let withdraw = PersonalRequest {
                    source: 2,
                    source_slot: cargo_slot,
                    destination: 0,
                    target: bag_slot,
                    count: 1,
                    item: item as u32,
                };
                let moved = plan_plain_move(&snapshot, &snapshot.characters[0], withdraw, now)
                    .unwrap()
                    .unwrap();
                assert_eq!(moved.target, i32::from(bag_slot));
                let state = moved.character.state().unwrap();
                assert!(
                    !state["durability"]
                        .as_object()
                        .unwrap()
                        .contains_key(&(131072 + i32::from(cargo_slot)).to_string())
                );
                if expected == 100 {
                    assert!(
                        !state["durability"]
                            .as_object()
                            .unwrap()
                            .contains_key(&bag_slot.to_string())
                    );
                } else {
                    assert_eq!(state["durability"][bag_slot.to_string()], json!(expected));
                }
                assert_eq!(state["durability"]["131079"], 65);
                snapshot.characters[0] = moved.character;
            }
            assert_eq!(snapshot.characters[0].state().unwrap(), original_state);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn durable_charm_personal_custody_rejects_unsupported_physical_state() {
        let now = 1_800_000_000;
        let item = crate::main_bag_moves::DURABLE_CHARM_IDS[0];
        let snapshot = fixture(9, 9, item, item);
        let deposit = PersonalRequest {
            source: 0,
            source_slot: 9,
            destination: 2,
            target: 1,
            count: 1,
            item: item as u32,
        };
        let original = snapshot.clone();
        assert!(
            plan_plain_move(
                &snapshot,
                &snapshot.characters[0],
                PersonalRequest {
                    target: 0,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan_plain_move(
                &snapshot,
                &snapshot.characters[0],
                PersonalRequest {
                    count: 2,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );
        for (key, value) in [
            ("inventory_locks", json!({"9":true})),
            ("inventory_locks", json!({"131073":true})),
            ("durability", json!({"9":101})),
            ("durability", json!({"9":-1})),
            ("durability", json!({"9":37,"131073":0})),
            ("durability", json!({" +9\0":37})),
            ("equipment_craft", json!({"9":{"Item":item}})),
            ("adventure_item_expiry", json!({"9":[item,now+60]})),
            ("skill_switch_cn", json!({})),
        ] {
            let mut blocked = snapshot.clone();
            let mut state = blocked.characters[0].state().unwrap();
            state[key] = value;
            blocked.characters[0].state_json = state.to_string();
            let before = blocked.clone();
            assert!(
                plan_plain_move(&blocked, &blocked.characters[0], deposit, now)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(blocked.characters, before.characters);
            assert_eq!(blocked.globals, before.globals);
            assert_eq!(blocked.revision, before.revision);
        }
        assert_eq!(snapshot.characters, original.characters);
    }

    #[test]
    fn held_bare_title_personal_custody_preserves_exact_individuals() {
        let now = 1_800_000_000;
        let title = 400330062u32;
        assert_eq!(move_range(i64::from(title)), Some(9));
        assert!(!ordinary_gear(i64::from(title)));
        // Durable native charms are not bare titles, even though their
        // separate checked custody route uses the same physical slot range.
        assert!(!crate::main_bag_moves::bare_title(400360007));
        assert!(!crate::main_bag_moves::bare_title(400360027));
        let initial = fixture(9, 9, i64::from(title), i64::from(title));
        let source = initial.clone();
        let deposit = PersonalRequest {
            source: 0,
            source_slot: 9,
            destination: 2,
            target: 0,
            count: 1,
            item: title,
        };
        assert!(
            plan_plain_move(&initial, &initial.characters[0], deposit, now)
                .unwrap()
                .is_none()
        );
        let result = plan_plain_move(
            &initial,
            &initial.characters[0],
            PersonalRequest {
                target: u16::MAX,
                ..deposit
            },
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(result.target, 1);
        let state = result.character.state().unwrap();
        assert_eq!(state["inventory"], json!([]));
        assert_eq!(
            state["personal_cargo_items"],
            json!([[0, title, 1], [1, title, 1]])
        );
        assert_eq!(initial.characters, source.characters);
        assert_eq!(initial.globals, source.globals);
        let mut saved = initial.clone();
        saved.characters[0] = result.character;
        let withdraw = PersonalRequest {
            source: 2,
            source_slot: 1,
            destination: 0,
            target: u16::MAX,
            count: 1,
            item: title,
        };
        let result = plan_plain_move(&saved, &saved.characters[0], withdraw, now)
            .unwrap()
            .unwrap();
        assert_eq!(result.target, 9);
        assert_eq!(
            result.character.state().unwrap(),
            source.characters[0].state().unwrap()
        );
        let quick = plan_plain_move(
            &saved,
            &saved.characters[0],
            PersonalRequest {
                target: 3,
                ..withdraw
            },
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(quick.target, 3);
        assert_eq!(
            quick.character.state().unwrap()["inventory"],
            json!([[3, title, 1]])
        );
        assert!(
            plan_plain_move(
                &saved,
                &saved.characters[0],
                PersonalRequest {
                    target: 65,
                    ..withdraw
                },
                now
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan_plain_move(
                &saved,
                &saved.characters[0],
                PersonalRequest {
                    count: 2,
                    ..withdraw
                },
                now
            )
            .unwrap()
            .is_none()
        );

        let full = fixture(9, 40, i64::from(title), i64::from(title));
        assert!(
            plan_plain_move(
                &full,
                &full.characters[0],
                PersonalRequest {
                    source_slot: 0,
                    ..withdraw
                },
                now
            )
            .unwrap()
            .is_none()
        );
        let mut full_cargo = initial.clone();
        let mut state = full_cargo.characters[0].state().unwrap();
        state["personal_cargo_items"] = json!(
            (0..8)
                .map(|slot| [i64::from(slot), i64::from(title), 1])
                .collect::<Vec<_>>()
        );
        full_cargo.characters[0].state_json = state.to_string();
        assert!(
            plan_plain_move(
                &full_cargo,
                &full_cargo.characters[0],
                PersonalRequest {
                    target: u16::MAX,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );

        for (key, value) in [
            ("inventory_locks", json!({"9":true})),
            ("inventory_locks", json!({"131073":true})),
            ("durability", json!({" +9\0":1})),
            ("equipment_craft", json!({"131073":{"Item":title}})),
            ("adventure_item_expiry", json!({"9":[title,now+60]})),
            ("skill_switch_cn", json!({})),
            ("unknown_slot_metadata", json!({"9":1})),
        ] {
            let mut blocked = initial.clone();
            let mut state = blocked.characters[0].state().unwrap();
            state[key] = value;
            blocked.characters[0].state_json = state.to_string();
            let original = blocked.clone();
            assert!(
                plan_plain_move(
                    &blocked,
                    &blocked.characters[0],
                    PersonalRequest {
                        target: 1,
                        ..deposit
                    },
                    now
                )
                .unwrap()
                .is_none()
            );
            assert_eq!(original.characters, blocked.characters);
            assert_eq!(original.globals, blocked.globals);
            assert_eq!(original.revision, blocked.revision);
        }
    }

    fn existing_ordinary_personal_move_case(item: u32) {
        let now = 1_800_000_000;
        let mut snapshot = fixture(65, 65, i64::from(item), i64::from(item));
        let mut state = snapshot.characters[0].state().unwrap();
        state["inventory"][0][2] = json!(2);
        state["gold"] = json!(7);
        state["cera"] = json!(0);
        snapshot.characters[0].state_json = state.to_string();
        let before = snapshot.clone();
        let deposit = PersonalRequest {
            source: 0,
            source_slot: 65,
            destination: 2,
            target: 0,
            count: 1,
            item,
        };
        let planned = plan_plain_move(&snapshot, &snapshot.characters[0], deposit, now)
            .unwrap()
            .unwrap();
        assert_eq!(planned.target, 0);
        let stored = planned.character.state().unwrap();
        assert_eq!(stored["inventory"], json!([[65, item, 1]]));
        assert_eq!(stored["personal_cargo_items"], json!([[0, item, 2]]));
        assert_eq!(stored["gold"], state["gold"]);
        assert_eq!(stored["cera"], state["cera"]);
        assert!(snapshot.characters == before.characters && snapshot.globals == before.globals);
        assert_eq!(snapshot.revision, before.revision);

        let mut stored_snapshot = snapshot.clone();
        stored_snapshot.characters[0] = planned.character;
        let withdraw = PersonalRequest {
            source: 2,
            source_slot: 0,
            destination: 0,
            target: 65,
            count: 1,
            item,
        };
        let returned = plan_plain_move(
            &stored_snapshot,
            &stored_snapshot.characters[0],
            withdraw,
            now,
        )
        .unwrap()
        .unwrap();
        let restored = returned.character.state().unwrap();
        assert_eq!(returned.target, 65);
        assert_eq!(restored["inventory"], state["inventory"]);
        assert_eq!(
            restored["personal_cargo_items"],
            state["personal_cargo_items"]
        );
        assert_eq!(restored["gold"], state["gold"]);
        assert_eq!(restored["cera"], state["cera"]);

        let full_bag = fixture(65, 96, 1107, i64::from(item));
        let auto = plan_plain_move(
            &full_bag,
            &full_bag.characters[0],
            PersonalRequest {
                target: u16::MAX,
                ..withdraw
            },
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(auto.target, 3);
        let auto_state = auto.character.state().unwrap();
        assert!(rows(&auto_state, now).unwrap().is_empty());
        let mut original_bag =
            crate::tutorial_flags::inventory(&full_bag.characters[0].state().unwrap(), now);
        original_bag.push((3, i64::from(item), 1));
        original_bag.sort_unstable();
        let mut actual_bag = crate::tutorial_flags::inventory(&auto_state, now);
        actual_bag.sort_unstable();
        assert_eq!(actual_bag, original_bag);

        let mut blocked_bag = full_bag.clone();
        let mut blocked_state = blocked_bag.characters[0].state().unwrap();
        let bag = blocked_state["inventory"].as_array_mut().unwrap();
        for slot in 3..=8 {
            bag.push(json!([slot, 1107, 1]));
        }
        blocked_bag.characters[0].state_json = blocked_state.to_string();
        let unchanged = blocked_bag.clone();
        assert!(
            plan_plain_move(
                &blocked_bag,
                &blocked_bag.characters[0],
                PersonalRequest {
                    target: u16::MAX,
                    ..withdraw
                },
                now,
            )
            .unwrap()
            .is_none()
        );
        assert!(
            blocked_bag.characters == unchanged.characters
                && blocked_bag.globals == unchanged.globals
        );
        assert_eq!(blocked_bag.revision, unchanged.revision);

        for lock in ["65", "131072"] {
            let mut locked = snapshot.clone();
            let mut state = locked.characters[0].state().unwrap();
            state["inventory_locks"] = json!({(lock):true});
            locked.characters[0].state_json = state.to_string();
            let unchanged = locked.clone();
            assert!(
                plan_plain_move(&locked, &locked.characters[0], deposit, now)
                    .unwrap()
                    .is_none()
            );
            assert!(
                locked.characters == unchanged.characters && locked.globals == unchanged.globals
            );
            assert_eq!(locked.revision, unchanged.revision);
        }

        let mut full_cargo = snapshot.clone();
        let mut state = full_cargo.characters[0].state().unwrap();
        state["personal_cargo_items"] =
            json!((0..8).map(|slot| [slot, 1107, 1]).collect::<Vec<_>>());
        full_cargo.characters[0].state_json = state.to_string();
        let unchanged = full_cargo.clone();
        assert!(
            plan_plain_move(
                &full_cargo,
                &full_cargo.characters[0],
                PersonalRequest {
                    target: u16::MAX,
                    ..deposit
                },
                now,
            )
            .unwrap()
            .is_none()
        );
        assert!(
            full_cargo.characters == unchanged.characters
                && full_cargo.globals == unchanged.globals
        );
        assert_eq!(full_cargo.revision, unchanged.revision);
        let mut overflow = snapshot.clone();
        let mut state = overflow.characters[0].state().unwrap();
        state["personal_cargo_items"][0][2] = json!(i32::MAX);
        overflow.characters[0].state_json = state.to_string();
        assert!(
            plan_plain_move(&overflow, &overflow.characters[0], deposit, now)
                .unwrap()
                .is_none()
        );
        let mut opaque = snapshot.clone();
        let mut state = opaque.characters[0].state().unwrap();
        state["adventure_item_expiry"] = json!({"65":[item,now+1]});
        opaque.characters[0].state_json = state.to_string();
        assert!(
            plan_plain_move(&opaque, &opaque.characters[0], deposit, now)
                .unwrap()
                .is_none()
        );
        assert!(
            plan_plain_move(
                &snapshot,
                &snapshot.characters[0],
                PersonalRequest {
                    count: 3,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan_plain_move(
                &snapshot,
                &snapshot.characters[0],
                PersonalRequest {
                    target: 8,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan_plain_move(
                &snapshot,
                &snapshot.characters[0],
                PersonalRequest {
                    target: 177,
                    ..withdraw
                },
                now
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(snapshot.characters, before.characters);
        assert_eq!(snapshot.globals, before.globals);
        assert_eq!(snapshot.revision, before.revision);
        assert!(!ordinary_recovery(490008899));
        assert!(!redirect_material(i64::from(item)));
    }

    #[test]
    fn existing_permanent_remy_personal_move_preserves_quantity_and_scope() {
        existing_ordinary_personal_move_case(2660671);
    }

    #[test]
    fn existing_alchemy_personal_move_preserves_quantity_and_scope() {
        for item in [1110, 1111, 1116, 1117] {
            existing_ordinary_personal_move_case(item);
        }
    }

    #[test]
    fn existing_group2_item_personal_move_preserves_quantity_and_scope() {
        existing_ordinary_personal_move_case(8);
    }

    // Detached existing owner state only. This test never changes cargo
    // capacity or introduces an acquisition. The source read oracle uses
    // the same raw array order and same ordinary stored counts.
    #[test]
    fn existing_over_capacity_ordinary_row_is_display_only() {
        let now = 1_800_000_000;
        let mut digest = 14_695_981_039_346_656_037u64;
        for item in [8474i64, 1107, 1113, 8] {
            let mut snapshot = fixture(65, 65, item, item);
            let row = &mut snapshot.characters[0];
            let mut state = row.state().unwrap();
            state["personal_cargo_items"] = json!([[8, item, 2], [7, item, 3]]);
            row.state_json = state.to_string();
            let original = snapshot.clone();
            let row = &snapshot.characters[0];
            assert_eq!(cargo_capacity(&state), 8);
            assert_eq!(rows(&state, now).unwrap(), vec![(8, item, 2), (7, item, 3)]);
            let bytes = personal_cargo_body(row, now).unwrap();
            assert_eq!(&bytes[..5], &[2, 8, 0, 2, 0]);
            assert_eq!(bytes.last(), Some(&0));
            assert_eq!(personal_cargo_body(row, now).unwrap(), bytes);
            for b in bytes {
                digest = (digest ^ u64::from(b)).wrapping_mul(1_099_511_628_211);
            }
            let withdraw = |slot, target| PersonalRequest {
                source: 2,
                source_slot: slot,
                destination: 0,
                target,
                count: 1,
                item: u32::try_from(item).unwrap(),
            };
            for target in [66, u16::MAX] {
                assert!(
                    plan_plain_move(&snapshot, row, withdraw(8, target), now)
                        .unwrap()
                        .is_none()
                );
            }
            let planned = plan_plain_move(&snapshot, row, withdraw(7, 66), now)
                .unwrap()
                .unwrap();
            assert_eq!(planned.target, 66);
            let after = planned.character.state().unwrap();
            assert_eq!(cargo_capacity(&after), 8);
            assert_eq!(rows(&after, now).unwrap(), vec![(7, item, 2), (8, item, 2)]);
            let mut bag = crate::tutorial_flags::inventory(&after, now);
            bag.sort_unstable();
            assert_eq!(bag, vec![(65, item, 1), (66, item, 1)]);
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
        println!(
            "NATIVE_ORDINARY_LEGACY_CARGO_CAPACITY_PASS templates=4 visible=8 capacity-excess=4 rejected=8 in-range-plans=4 aggregate={digest:016x} commits=0"
        );
    }

    #[test]
    fn original_auto_withdraw_uses_quickbar_only_for_consumables() {
        let now = 1_800_000_000;
        let request = |item| PersonalRequest {
            source: 2,
            source_slot: 0,
            destination: 0,
            target: u16::MAX,
            count: 1,
            item,
        };
        let full = fixture(9, 40, 10401, 10401);
        let original = full.clone();
        assert!(
            plan_plain_move(&full, &full.characters[0], request(10401), now)
                .unwrap()
                .is_none()
        );
        assert_eq!(full.characters, original.characters);
        assert_eq!(full.globals, original.globals);
        assert_eq!(full.revision, original.revision);

        for (snapshot, target, item) in [
            (fixture(9, 39, 10401, 10401), 40, 10401),
            (fixture(65, 96, 1107, 8474), 3, 8474),
        ] {
            let original = snapshot.clone();
            let row = &snapshot.characters[0];
            let planned = plan_plain_move(&snapshot, row, request(item), now)
                .unwrap()
                .unwrap();
            let before = row.state().unwrap();
            let after = planned.character.state().unwrap();
            assert_eq!(planned.target, target);
            assert!(rows(&after, now).unwrap().is_empty());
            let mut expected = crate::tutorial_flags::inventory(&before, now);
            expected.push((target, i64::from(item), 1));
            expected.sort_unstable();
            let mut actual = crate::tutorial_flags::inventory(&after, now);
            actual.sort_unstable();
            assert_eq!(actual, expected);
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }
}

#[cfg(test)]
mod ordinary_gear_consistency_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn known_catalog_and_opaque_instance_boundary() {
        for item in [8, 8474, 1107, 1113, 2660671, 1110, 1111, 1116, 1117] {
            assert!(ordinary_recovery(item));
            assert_eq!(plain_range(item), Some(65));
            assert_eq!(crate::period_inventory::classify(item), 0);
            assert!(!redirect_material(item));
        }
        assert!(!ordinary_recovery(10302653));
        for item in [10401, 14000, 20000, 27000] {
            assert!(ordinary_gear(item));
        }
        for item in [10416, 10420, 0, 10302653, 490022652] {
            assert!(!ordinary_gear(item));
        }
        let original = json!({"inventory":[[12,10401,1]],"personal_cargo_items":[],
             "equipment_craft":{"12":{"Item":10401,"Upgrade":3}},
             "durability":{"12":10}});
        assert!(gear_positions_known(&original, 12, 131076, 10401));
        for (name, value) in [
            ("unknown_slot_metadata", json!({"12":{"opaque":1}})),
            ("skill_switch_cn", json!({"ref":12})),
            ("equipment_craft", json!({"12":{"Item":10401,"Fusion":1}})),
            ("adventure_item_expiry", json!({"12":[10401,1900000000]})),
            ("change_ability", json!({"131076":[14000,65537]})),
        ] {
            let mut bad = original.clone();
            bad[name] = value;
            assert!(!gear_positions_known(&bad, 12, 131076, 10401), "{name}");
            assert_eq!(original["inventory"], json!([[12, 10401, 1]]));
        }
    }
}

#[cfg(test)]
mod existing_seal_reader_tests {
    use super::*;

    #[test]
    fn existing_seal_reader_reuses_normal_rows_and_keeps_original_byte_cast() {
        for (raw, expected_ids, expected_first, expected_second) in [
            (
                serde_json::json!({"count":2,"ids":[1,255],"w1":[0,8],"w2":[9,7]}),
                [1u8, 255],
                [0u8, 8],
                [9u8, 7],
            ),
            (
                serde_json::json!({"count":2,"ids":[-1,256],"w1":[257,-2],"w2":[0,-257]}),
                [255u8, 0],
                [1u8, 254],
                [0u8, 255],
            ),
        ] {
            let state = serde_json::json!({"unsealed":{"14":raw}});
            let unchanged = state.clone();
            let mut attributes = [11u8; 143];
            let mut expected = attributes;
            expected[61] = 2;
            expected[62..64].copy_from_slice(&expected_ids);
            expected[65..67].copy_from_slice(&expected_first);
            expected[68..70].copy_from_slice(&expected_second);
            expected[72] = 255;
            assert!(apply_slot_seal(&mut attributes, &state, 14));
            assert_eq!(attributes, expected);
            assert_eq!(state, unchanged);
        }
        let state = serde_json::json!({"unsealed":{
            "14":{"count":2,"ids":[1],"w1":[0,8],"w2":[9,7]}
        }});
        let mut attributes = [11u8; 143];
        let original = attributes;
        assert!(!apply_slot_seal(&mut attributes, &state, 14));
        assert_eq!(attributes, original);
    }
}
