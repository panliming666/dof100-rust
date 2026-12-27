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
fn bytes(record: &Value, name: &str, count: usize) -> Result<Option<Vec<u8>>, ()> {
    let Some(values) = record.get(name).and_then(Value::as_array) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for value in values {
        let Some(value) = integer(value)? else {
            return Ok(None);
        };
        out.push(value as u8);
    }
    Ok((out.len() == count).then_some(out))
}
struct Seal {
    count: u8,
    fields: [Vec<u8>; 3],
}
fn seal_at(state: &Value, key: i32) -> Option<Seal> {
    let map = state.get("unsealed")?.as_object()?;
    let mut found = None;
    'records: for (raw, record) in map {
        let Ok(slot) = raw.trim().parse::<i32>() else {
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
            match bytes(record, name, count as usize) {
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
        let Ok(slot) = raw.trim().parse::<i32>() else {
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
    attributes[61] = seal.count;
    attributes[72] = 255;
    for (field, values) in seal.fields.iter().enumerate() {
        attributes[62 + field * 3..62 + field * 3 + values.len()].copy_from_slice(values);
    }
    true
}

/// One UpdateItem14 core with the original cargo attribute remapping and craft.
pub fn core_row(state: &Value, slot: i32, item: i64, count: i64) -> Result<[u8; 153], StoreError> {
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
        template: item.clamp(0, i64::from(u32::MAX)) as u32,
        quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
        attributes,
    }
    .encode();
    NativeCraftView::read(state)?.apply_core(&mut core, canonical)?;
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
        body.extend(core_row(&state, slot, item, count)?);
    }
    body.push(0);
    Ok(body)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GearKinds {
    equipment: std::collections::BTreeSet<u32>,
}

// Source-pinned low-ID equipment family only. Special high-ID, timed and
// overridden categories require their own category/expiry contract.
fn ordinary_gear(item: i64) -> bool {
    static GEAR: std::sync::OnceLock<GearKinds> = std::sync::OnceLock::new();
    if !(10000..1_000_000).contains(&item) {
        return false;
    }
    GEAR.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../resources/native-entry/mailbox-item-kinds.json"
        ))
        .expect("pinned gear catalog")
    })
    .equipment
    .contains(&(item as u32))
}

const PROTOTYPE_VOUCHER: i64 = 10302653;

fn move_range(item: i64) -> Option<i32> {
    if item == PROTOTYPE_VOUCHER {
        Some(65)
    } else if ordinary_gear(item) {
        Some(9)
    } else {
        plain_range(item)
    }
}

/// Pinned ordinary non-instance stacks from the source ordinary3 catalog.
fn plain_range(item: i64) -> Option<i32> {
    match item {
        1065 | 6002 | 6004 => Some(65),
        3027 | 3028 | 3030 | 3142 | 3151 | 3156 => Some(121),
        3610 | 3619 => Some(233),
        _ => None,
    }
}
fn redirect_material(item: i64) -> bool {
    // Source account-cargo policy has [free] for these six material templates.
    // 3610/3619 have no free/account binding and must not redirect.
    matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156)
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
        && stack.2 <= i64::from(i32::MAX)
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
fn move_gear_attributes(state: &Value, next: &mut Value, from: i32, to: i32, now: i64) -> bool {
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
            let old = map.remove(&target).expect("target checked");
            if worn
                && matches!(name, "unsealed" | "durability")
                && map.get(&worn_key).is_none_or(Value::is_null)
            {
                map.insert(worn_key.clone(), old);
            }
        }
        if let Some(value) = map.remove(&from).filter(|v| !v.is_null()) {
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
    let prototype = item == PROTOTYPE_VOUCHER;
    let count = i64::from(request.count);
    if !(1..=i64::from(i32::MAX)).contains(&count) || ((gear || prototype) && count != 1) {
        return Ok(None);
    }
    let state = crate::selection_switch::commit_view(snapshot, row)?;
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
    let cap = if gear || prototype {
        1
    } else {
        i64::from(i32::MAX)
    };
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
                .chain((3..=8).filter(|_| !deposit && matches!(start, 9 | 65)))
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
    source.retain(|r| r.0 != source_slot);
    if from.2 > count {
        source.push((source_slot, item, from.2 - count));
    }
    let final_count = old.map_or(0, |r| r.2) + count;
    target.retain(|r| r.0 != target_slot);
    target.push((target_slot, item, final_count));
    // WithInventory always re-stamps source-visible bag; plain moves do not
    // call equipment/dated-item attribute transfer branches.
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    cargo_rows_write(&mut next, &cargo, now)?;
    let to_key = if deposit {
        131072 + target_slot
    } else {
        target_slot
    };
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
// An over-count of the actually observed positive canonical colorless
// crystal stack is an original C19 rejection only. It is outside the
// ordinary cargo transfer planner: never project a smaller hypothetical
// transfer, never refresh an old token, and never save or broadcast here.
pub(crate) fn oversized_fixed_deposit(
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &CharacterRecord,
    request: PersonalRequest,
    now: i64,
) -> bool {
    use dof100_domain::native_shared_materials::SharedMaterialKind;
    let kind = SharedMaterialKind::ColorlessCube;
    if request.source != 0
        || !matches!(request.destination, 2 | 12)
        || request.source_slot != kind.slot()
        || request.item != kind.item()
        || request.count == 0
        || selected.account_id != snapshot.account.id
        || crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id)
    {
        return false;
    }
    let Some(row) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return false;
    };
    if row != selected
        || !matches!(
            crate::selection_session::fixed_view_revision(snapshot, &row.account_id),
            Ok(Some(_))
        )
    {
        return false;
    }
    let Ok(view) = crate::inventory::runtime_row(snapshot, row, now) else {
        return false;
    };
    let Ok(state) = view.state() else {
        return false;
    };
    let Ok(rows) = crate::inventory::rows_at(&state, now) else {
        return false;
    };
    let mut at = rows.iter().filter(|r| r.0 == i32::from(kind.slot()));
    let Some(&(_, item, count)) = at.next() else {
        return false;
    };
    at.next().is_none()
        && item == i64::from(kind.item())
        && count > 0
        && count < i64::from(request.count)
}
pub fn execute_plain_move(
    store: &crate::store::NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    request: PersonalRequest,
    now: i64,
) -> Result<Option<PersonalMoveResult>, StoreError> {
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
    let reject = || PersonalMoveResult {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
    };
    if phase != "Town" || selected.is_none() {
        return Ok(Some(reject()));
    }
    if move_range(i64::from(request.item)).is_none() {
        if request.source == 0
            && request.destination == 2
            && request.item == 3037
            && request.source_slot == 367
            && let Some(selected) = selected
            && let Ok(snapshot) = store.account_snapshot(&selected.account_id)
            && oversized_fixed_deposit(&snapshot, selected, request, now)
        {
            return Ok(Some(reject()));
        }
        return Ok(None);
    }
    let selected = selected.expect("checked");
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(Some(reject()));
    };
    let plan = if row == selected {
        plan_plain_move(&snapshot, row, request, now)?
    } else {
        None
    };
    let Some(plan) = plan else {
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
                    rejected.packets.push(packet(
                        0,
                        13,
                        crate::inventory::main_bag_body(&snapshot, row, now)?,
                    ));
                    rejected
                        .packets
                        .push(packet(0, 13, personal_cargo_body(row, now)?));
                    rejected.prepared = Some(crate::store::PreparedSessionCommand {
                        snapshot: snapshot.clone(),
                        character: row.clone(),
                        packets: Vec::new(),
                    });
                }
            }
        }
        return Ok(Some(rejected));
    };
    let prepared =
        match store.save_native_world_stage(&snapshot, &plan.character, &snapshot.globals, true) {
            Ok(saved) => saved,
            Err(_) => return Ok(Some(reject())),
        };
    let mut ack = vec![1, request.source];
    ack.extend(request.source_slot.to_le_bytes());
    ack.extend(request.count.to_le_bytes());
    ack.push(request.destination);
    ack.extend((plan.target as u16).to_le_bytes());
    let mut packets = vec![
        packet(1, 19, ack),
        packet(
            0,
            13,
            crate::inventory::main_bag_body(&prepared.snapshot, &prepared.character, now)?,
        ),
        packet(0, 13, personal_cargo_body(&prepared.character, now)?),
    ];
    if redirect_material(i64::from(request.item)) {
        let visible = crate::inventory::runtime_row(&prepared.snapshot, &prepared.character, now)?;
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
    Ok(Some(PersonalMoveResult {
        prepared: Some(prepared),
        packets,
    }))
}
