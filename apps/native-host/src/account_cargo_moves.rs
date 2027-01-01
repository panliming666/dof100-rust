//! Source C19 account warehouse transfer; only the verified ordinary
//! material/consumable and ordinary free-binding single instances, plus legacy single prototype
//! withdrawal are routed here. The account record and selected role share
//! one world CAS. Live delivery to another socket is a separate boundary.
use crate::{
    account_cargo,
    personal_cargo::{PersonalMoveResult, PersonalRequest, rows},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::OnceLock;
const PROTOTYPE: i64 = 10302653;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
/// The fd72 exception is restricted to its three audited templates. An
/// explicit attachment policy is interpreted before granting permission.
pub fn confirmed_box_policy(item: i64, binding: Option<&str>, unsealed: bool) -> bool {
    if !matches!(item, 490710858 | 490711115 | 490711030) {
        return false;
    }
    if binding.is_none_or(|value| value.trim().is_empty()) {
        return true;
    }
    matches!(binding, Some("[free]" | "[account]"))
        || !unsealed && matches!(binding, Some("[sealing]" | "[sealing trade]"))
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ConfirmedBox {
    item: i64,
    binding: Option<String>,
    start: i32,
    end: i32,
    capacity: i64,
    separate: bool,
    voucher_days: i32,
    durability: i32,
    shared_stone: bool,
    raid: bool,
    daily: bool,
    special: bool,
    monday: bool,
    monthly: bool,
    adventure: bool,
    gift: bool,
    sealed_allowed: bool,
    unsealed_allowed: bool,
}
pub fn confirmed_box_metadata() -> Result<Value, StoreError> {
    serde_json::from_str(include_str!(
        "../resources/native-entry/account-cargo-boxes-fd72.json"
    ))
    .map_err(|_| invalid())
}
fn confirmed_box(item: i64) -> Option<&'static ConfirmedBox> {
    static DATA: OnceLock<Option<Vec<ConfirmedBox>>> = OnceLock::new();
    DATA.get_or_init(|| {
        let source = confirmed_box_metadata().ok()?;
        if source["Schema"] != 1
            || source["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || source["Profile"] != "isolated-original-factory-no-mod-overrides"
            || source["FactoryBindings"] != 0
        {
            return None;
        }
        let rows: Vec<ConfirmedBox> = serde_json::from_value(source["Items"].clone()).ok()?;
        if rows.iter().map(|row| row.item).collect::<Vec<_>>() != [490710858, 490711030, 490711115]
            || rows.iter().any(|row| {
                row.start != 65
                    || row.end != 120
                    || !(1..=i64::from(i32::MAX)).contains(&row.capacity)
                    || row.voucher_days != 0
                    || row.durability != 0
                    || row.shared_stone
                    || row.raid
                    || row.daily
                    || row.special
                    || row.monday
                    || row.monthly
                    || row.adventure
                    || !row.gift
                    || row.separate
                    || row.sealed_allowed
                        != confirmed_box_policy(row.item, row.binding.as_deref(), false)
                    || row.unsealed_allowed
                        != confirmed_box_policy(row.item, row.binding.as_deref(), true)
            })
        {
            return None;
        }
        Some(rows)
    })
    .as_ref()?
    .iter()
    .find(|row| row.item == item)
}
pub fn confirmed_box_request(body: &[u8]) -> bool {
    parse_request(body)
        .is_some_and(|request| confirmed_box(i64::from(request.route.item)).is_some())
}
pub fn confirmed_box_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: AccountRequest,
    now: i64,
) -> Result<Option<(CharacterRecord, Value, i32)>, StoreError> {
    if confirmed_box(i64::from(request.route.item)).is_none() {
        return Ok(None);
    }
    plan(snapshot, row, request.route, now)
        .map(|value| value.map(|value| (value.character, value.globals, value.target)))
}
fn ordinary_gear(item: i64) -> bool {
    crate::main_bag_moves::ordinary_gear(item)
}
// Source account policy explicitly lists these ordinary recovery stacks
// as free. The tutorial recovery template 8474 is trade-bound.
fn shared_recovery(item: i64) -> bool {
    matches!(item, 1107 | 1113)
}
fn growth_shared_stack(item: i64) -> Option<(i32, i64)> {
    let row = crate::main_bag_moves::growth_stack(item)?;
    (matches!(row.0, 65 | 121)
        && crate::game::item_categories::custody_contains("shared", u32::try_from(item).ok()?))
    .then_some(row)
}
// List 12 uses a virtual list 2 to move equipment attributes. Personal
// sort pins belong to the character's actual list 2, not to the shared one.
fn virtual_transfer(
    owner: &CharacterRecord,
    account: &Value,
) -> Result<CharacterRecord, StoreError> {
    let mut row = account_cargo::virtual_row(owner, account)?;
    if crate::campaign86::k_profile() && row.state_json.contains("sort_lock") {
        let mut state = row.state()?;
        if let Some(map) = state["sort_lock"].as_object_mut() {
            map.retain(|k, _| !cargo_key(k));
            row.state_json = state.to_string();
        }
    }
    Ok(row)
}
fn deposit_binding(item: i64) -> bool {
    ordinary_gear(item)
        || growth_shared_stack(item).is_some()
        || shared_recovery(item)
        || confirmed_box(item).is_some_and(|row| {
            confirmed_box_policy(item, row.binding.as_deref(), false)
                && confirmed_box_policy(item, row.binding.as_deref(), true)
        })
        || matches!(
            item,
            1065 | 6002 | 6004 | 3027 | 3028 | 3030 | 3142 | 3151 | 3156
        )
        || crate::plain_material_catalog::lookup(item).is_some()
}

fn plain_range(item: i64) -> Option<i32> {
    if let Some(row) = confirmed_box(item) {
        return Some(row.start);
    }
    if let Some((start, _)) = growth_shared_stack(item) {
        return Some(start);
    }
    if ordinary_gear(item) {
        return Some(9);
    }
    match item {
        1065 | 6002 | 6004 | PROTOTYPE => Some(65),
        _ if shared_recovery(item) => Some(65),
        3027 | 3028 | 3030 | 3142 | 3151 | 3156 | 10002610 | 10002617 => Some(121),
        3610 | 3619 => Some(233),
        _ => crate::plain_material_catalog::lookup(item).map(|entry| entry.start),
    }
}
fn redirect_material(item: i64) -> bool {
    // Source account-cargo policy has [free] for these six material templates.
    // 3610/3619 have no free/account binding and must not redirect.
    matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156)
        || crate::plain_material_catalog::lookup(item).is_some()
}
type ItemStack = (i32, i64, i64);
fn allowed_bag(state: &Value, item: i64, slot: i32) -> bool {
    let Some(start) = plain_range(item) else {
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
pub struct AccountRequest {
    route: PersonalRequest,
    original_source: u8,
    original_destination: u8,
    target_item: u32,
}
pub fn parse_request(body: &[u8]) -> Option<AccountRequest> {
    if body.len() != 28 {
        return None;
    }
    let from = body[0];
    let to = body[11];
    if from != 12 && to != 12 {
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
    Some(AccountRequest {
        route: PersonalRequest {
            source: alias(from),
            source_slot: slot(from, u16::from_le_bytes(body[1..3].try_into().ok()?)),
            destination: alias(to),
            target: slot(to, u16::from_le_bytes(body[12..14].try_into().ok()?)),
            count: u32::from_le_bytes(body[7..11].try_into().ok()?),
            item: u32::from_le_bytes(body[3..7].try_into().ok()?),
        },
        original_source: from,
        original_destination: to,
        target_item: u32::from_le_bytes(body[14..18].try_into().ok()?),
    })
}

fn cargo_key(key: &str) -> bool {
    key.trim_matches([' ', '\t', '\n', '\r', '\u{000b}', '\u{000c}'])
        .parse::<i32>()
        .is_ok_and(|n| (131072..196608).contains(&n))
}
fn attributes(state: &Value) -> Value {
    let mut root = serde_json::Map::new();
    for &name in account_cargo::attribute_fields() {
        let mut found = serde_json::Map::new();
        if let Some(map) = state.get(name).and_then(Value::as_object) {
            found.extend(
                map.iter()
                    .filter(|(k, _)| cargo_key(k))
                    .map(|(k, v)| (k.clone(), v.clone())),
            );
        }
        root.insert(name.to_owned(), Value::Object(found));
    }
    Value::Object(root)
}
fn copy_stamps(target: &mut Value, source: &Value) -> Result<(), StoreError> {
    let target = target.as_object_mut().ok_or_else(invalid)?;
    for &name in account_cargo::stamp_fields() {
        if let Some(v) = source
            .get(name)
            .filter(|v| !v.is_null() && !v.is_array() && !v.is_object())
        {
            target.insert(name.to_owned(), v.clone());
        } else {
            target.remove(name);
        }
    }
    Ok(())
}
fn plain_projection(snapshot: &Value) -> bool {
    snapshot.as_object().is_some_and(|v| {
        v.keys().all(|k| {
            matches!(k.as_str(), "Capacity" | "Gold" | "Items" | "Attributes")
                || account_cargo::stamp_fields().contains(&k.as_str())
        }) && snapshot.get("Attributes").is_none_or(|attrs| {
            attrs.is_null()
                || attrs.as_object().is_some_and(|map| {
                    map.iter().all(|(k, v)| {
                        account_cargo::attribute_fields().contains(&k.as_str()) && v.is_object()
                    })
                })
        })
    })
}
fn blocked_craft(state: &Value, slot: i32, item: i64) -> bool {
    state
        .get("equipment_craft")
        .and_then(|v| v.get(slot.to_string()))
        .is_some_and(|v| {
            v.get("Item").and_then(Value::as_i64) == Some(item)
                && (["PurifiedSoul", "Inherited", "BoundByWear"]
                    .iter()
                    .any(|k| v.get(*k).and_then(Value::as_bool) == Some(true))
                    || v.get("Fusion").is_some_and(|v| !v.is_null())
                    || v.get("GrowthUntil")
                        .and_then(Value::as_i64)
                        .is_some_and(|end| end > 0))
        })
}
// Account-owned ordinary instances cannot carry an opaque record or a
// protected/bound instance between character ownership domains. The original
// physical personal warehouse is restored separately from the virtual view.
fn ordinary_shared_gear_safe(
    state: &Value,
    before: &Value,
    source: ItemStack,
    deposit: bool,
    target: i32,
) -> bool {
    let item = source.1;
    let from = if deposit { source.0 } else { 131072 + source.0 };
    let to = if deposit { 131072 + target } else { target };
    if !ordinary_gear(item)
        || source.2 != 1
        || !plain_projection(before)
        || !exact_triple(state, !deposit, source)
        || !crate::personal_cargo::gear_positions_known(state, from, to, item)
        || blocked_craft(state, from, item)
        || blocked_craft(state, to, item)
    {
        return false;
    }
    let from_key = from.to_string();
    let to_key = to.to_string();
    // A raw legacy/expired row must not be overwritten by a transfer.
    let rows = if deposit {
        "personal_cargo_items"
    } else {
        "inventory"
    };
    if state.get(rows).filter(|v| !v.is_null()).is_some_and(|v| {
        v.as_array().is_none_or(|rows| {
            rows.iter()
                .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(target)))
        })
    }) || account_cargo::attribute_fields()
        .iter()
        .any(|name| state[*name].get(&to_key).is_some_and(|v| !v.is_null()))
    {
        return false;
    }
    if let Some(craft) = state["equipment_craft"]
        .get(&from_key)
        .filter(|v| !v.is_null())
        && (craft.as_object().is_none_or(|m| {
            m.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "Item"
                        | "Type"
                        | "Value"
                        | "Upgrade"
                        | "Quality"
                        | "EnchantCard"
                        | "EnchantStage"
                        | "Forge"
                )
            })
        }) || craft["Item"].as_i64() != Some(item))
    {
        return false;
    }
    if let Some(change) = state["change_ability"]
        .get(&from_key)
        .filter(|v| !v.is_null())
        && !change
            .as_array()
            .is_some_and(|v| v.len() == 2 && v[0].as_i64() == Some(item) && v[1].as_u64().is_some())
    {
        return false;
    }
    if let Some(seal) = state["unsealed"].get(&from_key).filter(|v| !v.is_null())
        && !seal.as_object().is_some_and(|v| {
            v.keys()
                .all(|k| matches!(k.as_str(), "count" | "ids" | "w1" | "w2"))
        })
    {
        return false;
    }
    true
}
fn voucher_withdrawal(state: &Value, next: &mut Value, from: i32, to: i32) -> bool {
    // The account policy denies new deposits of this trade-bound voucher.
    // Only legacy single-copy withdrawals are implemented; do not apply
    // personal-cargo's separate legacy split rule to account-owned stock.
    const KEY: &str = "adventure_item_expiry";
    let from = from.to_string();
    let to = to.to_string();
    let old = state[KEY].get(&from).filter(|v| !v.is_null()).cloned();
    if let Some(entry) = &old
        && !entry.as_array().is_some_and(|r| {
            r.len() == 2
                && r[0].as_i64() == Some(PROTOTYPE)
                && r[1].as_i64().is_some_and(|end| end > 0)
        })
    {
        return false;
    }
    if next.get(KEY).is_none_or(Value::is_null) {
        next[KEY] = json!({});
    }
    let Some(map) = next[KEY].as_object_mut() else {
        return false;
    };
    map.remove(&from);
    if let Some(old) = old {
        map.insert(to, old);
    } else {
        map.remove(&to);
    }
    if map.is_empty() {
        next.as_object_mut().expect("object").remove(KEY);
    }
    true
}
struct Plan {
    character: CharacterRecord,
    globals: Value,
    target: i32,
}
// Only the account view moves. Personal cargo may have a different capacity.
fn reposition(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    req: AccountRequest,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let request = req.route;
    if !crate::campaign86::single_awakening()
        || row.account_id != snapshot.account.id
        || (request.source, request.destination) != (12, 12)
    {
        return Ok(None);
    }
    let mut account = account_cargo::account_snapshot(&snapshot.globals, &row.account_id)?;
    let Some(capacity) = account["Capacity"]
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
    else {
        return Ok(None);
    };
    let virtual_row = virtual_transfer(row, &account)?;
    // Do not discard expired or noncanonical rows during a drag.
    let visible = rows(&virtual_row.state()?, now)?;
    if account["Items"] != json!(visible)
        || account.get("Attributes").is_some_and(|a| {
            !a.is_null()
                && a.as_object().is_none_or(|fields| {
                    fields
                        .keys()
                        .any(|k| !account_cargo::attribute_fields().contains(&k.as_str()))
                })
        })
    {
        return Ok(None);
    }
    let swap = crate::personal_cargo_swap::SwapRequest {
        source: request.source_slot,
        target: request.target,
        item: request.item,
        destination_item: req.target_item,
        count: request.count,
    };
    let Some(moved) = crate::personal_cargo_swap::in_capacity(&virtual_row, swap, now, capacity)?
    else {
        return Ok(None);
    };
    let state = moved.state()?;
    account["Items"] = state["personal_cargo_items"].clone();
    account["Attributes"] = attributes(&state);
    let mut globals = snapshot.globals.clone();
    globals["AccountCargoItems"][&row.account_id] = json!(account.to_string());
    Ok(Some(Plan {
        character: row.clone(),
        globals,
        target: i32::from(request.target),
    }))
}

fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: PersonalRequest,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    if row.account_id != snapshot.account.id {
        return Ok(None);
    }
    let deposit = request.source == 0 && request.destination == 12;
    if !(deposit || request.source == 12 && request.destination == 0) {
        return Ok(None);
    }
    let item = i64::from(request.item);
    let Some(start) = plain_range(item) else {
        return Ok(None);
    };
    let voucher = item == PROTOTYPE;
    let gear = start == 9;
    let count = i64::from(request.count);
    let cap = if voucher || gear {
        1
    } else if let Some(row) = confirmed_box(item) {
        row.capacity
    } else if let Some((_, cap)) = growth_shared_stack(item) {
        cap
    } else if matches!(item, 10002610 | 10002617) {
        // Trade-bound source materials may be withdrawn from a legacy account
        // warehouse, but deposit_binding remains false for these templates.
        1000
    } else {
        crate::plain_material_catalog::lookup(item)
            .map_or(i64::from(i32::MAX), |entry| entry.capacity)
    };
    if !(1..=cap).contains(&count) || (deposit && !deposit_binding(item)) {
        return Ok(None);
    }
    let before = account_cargo::account_snapshot(&snapshot.globals, &row.account_id)?;
    let Some(capacity) = before["Capacity"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| (1..=65535).contains(n))
    else {
        return Ok(None);
    };
    let cargo_end = capacity - 1;
    let physical = row.state()?;
    let virtual_row = virtual_transfer(row, &before)?;
    let state = crate::selection_switch::commit_view(snapshot, &virtual_row)?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let mut cargo = rows(&state, now)?;
    let source_slot = i32::from(request.source_slot);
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
    let Some(from) = source.iter().find(|r| r.0 == source_slot).copied() else {
        return Ok(None);
    };
    let from_key = if deposit {
        source_slot
    } else {
        131072 + source_slot
    };
    let recovery = shared_recovery(item) || growth_shared_stack(item).is_some();
    let newly_cataloged = recovery
        || confirmed_box(item).is_some()
        || (crate::plain_material_catalog::lookup(item).is_some()
            && !matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156));
    if recovery
        && (crate::period_inventory::classify(item) != 0
            || (deposit && !allowed_bag(&state, item, source_slot)))
    {
        return Ok(None);
    }
    if newly_cataloged
        && (from.2 > cap
            || !exact_triple(&state, !deposit, from)
            || unmapped(&state, !deposit)
            || unmapped(&state, deposit)
            || slot_evidence(&state, from_key))
    {
        return Ok(None);
    }
    if from.1 != item
        || from.2 < count
        || ((voucher || gear) && from.2 != 1)
        || (gear && deposit && !allowed_bag(&state, item, source_slot))
        || crate::tutorial_flags::locked(&state, from_key)
        || (deposit
            && (source_slot < 3
                || (177..=232).contains(&source_slot)
                || blocked_craft(&state, source_slot, item)))
        || (!deposit && !(0..=cargo_end).contains(&source_slot))
    {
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
        && plain_projection(&before)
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
    if gear && !ordinary_shared_gear_safe(&state, &before, from, deposit, target_slot) {
        return Ok(None);
    }
    if newly_cataloged {
        let to_key = if deposit {
            131072 + target_slot
        } else {
            target_slot
        };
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
    }
    let final_count = old.map_or(0, |r| r.2) + count;
    target.retain(|r| r.0 != target_slot);
    target.push((target_slot, item, final_count));
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    cargo_rows_write(&mut next, &cargo, now)?;
    if gear
        && !crate::personal_cargo::move_gear_attributes(
            &state,
            &mut next,
            from_key,
            if deposit {
                131072 + target_slot
            } else {
                target_slot
            },
            now,
        )
    {
        return Ok(None);
    }
    if voucher && !voucher_withdrawal(&state, &mut next, from_key, target_slot) {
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
    let mut account_after = before.clone();
    account_after["Items"] = next["personal_cargo_items"].clone();
    copy_stamps(&mut account_after, &next)?;
    account_after["Attributes"] = attributes(&next);
    let mut original_snapshot =
        json!({"Items":physical.get("personal_cargo_items"),"Attributes":attributes(&physical)});
    copy_stamps(&mut original_snapshot, &physical)?;
    let mut temp = row.clone();
    temp.state_json = next.to_string();
    let restored = account_cargo::virtual_row(&temp, &original_snapshot)?;
    let mut restored = restored.state()?;
    if crate::campaign86::k_profile()
        && let Some(pins) = physical.get("sort_lock")
    {
        restored["sort_lock"] = pins.clone();
    }
    if physical
        .get("personal_cargo_items")
        .is_none_or(Value::is_null)
    {
        restored
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("personal_cargo_items");
    }
    let character = crate::ordinary3_pickup::commit_candidate(snapshot, row, restored, now)?;
    let mut globals = snapshot.globals.clone();
    globals
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("AccountCargoItems")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(row.account_id.clone(), json!(account_after.to_string()));
    Ok(Some(Plan {
        character,
        globals,
        target: target_slot,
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
pub struct ConfirmedBoxOutcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
/// The three fd72 boxes reuse the original warehouse planner, with explicit
/// old logical/raw/hidden authority and source partial-publication boundaries.
pub fn execute_confirmed_boxes(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    current_owner: bool,
    phase: &str,
    req: AccountRequest,
    now: i64,
) -> Result<Option<ConfirmedBoxOutcome>, StoreError> {
    let request = req.route;
    let item = i64::from(request.item);
    if confirmed_box(item).is_none() {
        return Ok(None);
    }
    let mut fail = vec![0];
    fail.extend(2u16.to_le_bytes());
    fail.push(if selected.is_some() {
        request.source
    } else {
        req.original_source
    });
    fail.push(if selected.is_some() {
        request.destination
    } else {
        req.original_destination
    });
    fail.extend(request.item.to_le_bytes());
    let reject = || ConfirmedBoxOutcome {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
        publication_failure: None,
    };
    let Some(selected) = selected.filter(|_| {
        current_owner
            && phase == "Town"
            && matches!((request.source, request.destination), (0, 12) | (12, 0))
    }) else {
        return Ok(Some(reject()));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(Some(reject())),
        Err(e) => return Err(e),
    };
    let fresh = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id)
        .ok_or_else(invalid)?;
    let authorized_row = requested
        .map(|old| crate::myth_light_fd72::authorized_physical(&snapshot, selected, old))
        .transpose()?
        .flatten();
    let planned = if let Some(physical) = authorized_row {
        plan(&snapshot, &physical, request, now)?
    } else {
        None
    };
    let Some(planned) = planned else {
        let mut rejected = reject();
        // Original failure resync explicitly reads a fresh role and may adopt
        // it even when the rejected Selected was stale. This never commits.
        if request.source == 0
            && request.destination == 12
            && request.count > 0
            && deposit_binding(item)
        {
            let state = fresh.state()?;
            let slot = i32::from(request.source_slot);
            let bag = crate::tutorial_flags::inventory(&state, now);
            if (3..=288).contains(&slot)
                && allowed_bag(&state, item, slot)
                && bag.iter().filter(|row| row.0 == slot).count() == 1
                && let Some(row) = bag.iter().find(|row| {
                    row.0 == slot
                        && row.1 == item
                        && (1..=i64::from(u32::MAX)).contains(&row.2)
                        && row.2 < i64::from(request.count)
                })
                && plan(
                    &snapshot,
                    fresh,
                    PersonalRequest {
                        count: row.2 as u32,
                        ..request
                    },
                    now,
                )?
                .is_some()
            {
                rejected.prepared = Some(PreparedSessionCommand {
                    snapshot: snapshot.clone(),
                    character: fresh.clone(),
                    packets: Vec::new(),
                });
                rejected.publication_failure = (|| {
                    rejected.packets.push(packet(
                        0,
                        13,
                        crate::inventory::main_bag_body(&snapshot, fresh, now)?,
                    ));
                    rejected.packets.push(packet(
                        0,
                        13,
                        account_cargo::account_cargo_body(&snapshot, fresh, now)?,
                    ));
                    Ok::<(), StoreError>(())
                })()
                .err();
            }
        }
        return Ok(Some(rejected));
    };
    let mut candidate = planned.character.clone();
    candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    let saved = match store.save_native_world_stage(&snapshot, &candidate, &planned.globals, true) {
        Ok(v) => v,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(Some(reject())),
    };
    let mut ack = vec![1, request.source];
    ack.extend(request.source_slot.to_le_bytes());
    ack.extend(request.count.to_le_bytes());
    ack.push(request.destination);
    ack.extend((planned.target as u16).to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    let publication_failure = (|| {
        packets.push(packet(
            0,
            13,
            crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?,
        ));
        packets.push(packet(
            0,
            13,
            account_cargo::account_cargo_body(&saved.snapshot, &saved.character, now)?,
        ));
        Ok::<(), StoreError>(())
    })()
    .err();
    Ok(Some(ConfirmedBoxOutcome {
        prepared: Some(saved),
        packets,
        publication_failure,
    }))
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested_fixed_revision: Option<i64>,
    phase: &str,
    req: AccountRequest,
    now: i64,
) -> Result<Option<PersonalMoveResult>, StoreError> {
    crate::personal_cargo::legacy_move_result(execute_with_authority(
        store,
        selected,
        requested_fixed_revision,
        phase,
        req,
        now,
        None,
    ))
}
pub fn execute_requested(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    phase: &str,
    req: AccountRequest,
    now: i64,
) -> Result<Option<crate::personal_cargo::RequestedMoveResult>, StoreError> {
    execute_with_authority(
        store,
        selected,
        requested.and_then(|old| old.fixed_revision),
        phase,
        req,
        now,
        Some(requested),
    )
}
fn execute_with_authority(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested_fixed_revision: Option<i64>,
    phase: &str,
    req: AccountRequest,
    now: i64,
    authority: Option<Option<&crate::selection_session::RequestedRoster>>,
) -> Result<Option<crate::personal_cargo::RequestedMoveResult>, StoreError> {
    let request = req.route;
    let mut fail = vec![0];
    fail.extend(2u16.to_le_bytes());
    fail.push(if selected.is_some() {
        request.source
    } else {
        req.original_source
    });
    fail.push(if selected.is_some() {
        request.destination
    } else {
        req.original_destination
    });
    fail.extend(request.item.to_le_bytes());
    let reject = || crate::personal_cargo::RequestedMoveResult {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
        publication_failure: None,
    };
    let internal =
        crate::campaign86::single_awakening() && (request.source, request.destination) == (12, 12);
    if phase != "Town"
        || selected.is_none()
        || !(internal
            || (request.source == 0 && request.destination == 12)
            || (request.source == 12 && request.destination == 0))
    {
        return Ok(Some(reject()));
    }
    let item = i64::from(request.item);
    // Gold belongs to the separate GM wallet panel in this source revision.
    // A gameplay C19 list12 request for template 0 is an item-move failure,
    // not an invented gold transfer operation.
    if item == 0 || (!internal && item == 8474) {
        return Ok(Some(reject()));
    }
    if !internal && plain_range(item).is_none() {
        // Always finish the client drag, without relaxing shared-cargo binding.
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
    let current_fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?;
    let planned = if source_authorized
        || authority.is_none()
            && row == selected
            && requested_fixed_revision == current_fixed_revision
    {
        if internal {
            reposition(&snapshot, row, req, now)?
        } else {
            plan(&snapshot, row, request, now)?
        }
    } else {
        None
    };
    let Some(planned) = planned else {
        let row = if authority.is_some() { fresh_row } else { row };
        let mut rejected = reject();
        if request.source == 0
            && request.destination == 12
            && deposit_binding(item)
            && !ordinary_gear(item)
            && (3..=288).contains(&request.source_slot)
            && request.count > 0
        {
            let state = row.state()?;
            let source = i32::from(request.source_slot);
            if allowed_bag(&state, item, source) {
                let bag = crate::tutorial_flags::inventory(&state, now);
                if bag.iter().filter(|r| r.0 == source).count() == 1
                    && let Some(r) = bag.iter().find(|r| {
                        r.0 == source && r.1 == item && r.2 > 0 && r.2 < i64::from(request.count)
                    })
                    && plan(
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
                    rejected.prepared = Some(PreparedSessionCommand {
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
                        rejected.packets.push(packet(
                            0,
                            13,
                            account_cargo::account_cargo_body(&snapshot, row, now)?,
                        ));
                        Ok::<(), StoreError>(())
                    })()
                    .err();
                }
            }
        }
        return Ok(Some(rejected));
    };
    if ordinary_gear(item) {
        let mut projected = snapshot.clone();
        projected.globals = planned.globals.clone();
        if crate::inventory::main_bag_body(&projected, &planned.character, now).is_err()
            || account_cargo::account_cargo_body(&projected, &planned.character, now).is_err()
        {
            return Ok(Some(reject()));
        }
    }
    let mut candidate = planned.character.clone();
    if authority.is_some() {
        candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    }
    let saved = match store.save_native_world_stage(&snapshot, &candidate, &planned.globals, true) {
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
    ack.extend((planned.target as u16).to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    let publication_failure = (|| {
        packets.push(packet(
            0,
            13,
            crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?,
        ));
        packets.push(packet(
            0,
            13,
            account_cargo::account_cargo_body(&saved.snapshot, &saved.character, now)?,
        ));
        if redirect_material(item) {
            let visible = crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)?;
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
    Ok(Some(crate::personal_cargo::RequestedMoveResult {
        prepared: Some(saved),
        packets,
        publication_failure,
    }))
}

#[cfg(test)]
mod ordinary_shared_gear_tests {
    use super::*;
    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_capacity_and_account_transfer_preserve_personal_pins() {
        let mut s = crate::ordinary_hell::tests::fixture(json!([
            [10, 101030473, 1],
            [11, 400080187, 1],
            [66, 899, 2],
            [68, 1198, 1]
        ]));
        let mut state = s.characters[0].state().unwrap();
        state["personal_cargo_items"] = json!([[0, 3341, 1999999000]]);
        state["sort_lock"] = json!({"131072":3341});
        state["durability"] = json!({"10":31,"11":25});
        state["quest_clear_counts"] = json!({"110":10,"12":11,"43":66});
        s.characters[0].state_json = state.to_string();
        let account = s.characters[0].account_id.clone();
        s.globals["AccountCargoCapacity"][&account] = json!(16);
        let now = 1798300000;
        for (slot, item, count) in [(10, 101030473, 1), (11, 400080187, 1), (66, 899, 2)] {
            let request = PersonalRequest {
                source: 0,
                destination: 12,
                source_slot: slot,
                target: 0,
                item,
                count,
            };
            assert!(
                plan(
                    &s,
                    &s.characters[0],
                    PersonalRequest {
                        source_slot: 68,
                        item: 1198,
                        count: 1,
                        ..request
                    },
                    now
                )
                .unwrap()
                .is_none()
            );
            let p = plan(&s, &s.characters[0], request, now).unwrap().unwrap();
            s.globals = p.globals;
            s.characters[0] = p.character;
            let wire = account_cargo::account_cargo_body(&s, &s.characters[0], now).unwrap();
            assert_eq!(&wire[..9], &[12, 16, 0, 0, 0, 0, 0, 1, 0]);
            assert_eq!(
                s.characters[0].state().unwrap()["sort_lock"],
                state["sort_lock"]
            );
            let p = plan(
                &s,
                &s.characters[0],
                PersonalRequest {
                    source: 12,
                    destination: 0,
                    source_slot: 0,
                    target: slot,
                    ..request
                },
                now,
            )
            .unwrap()
            .unwrap();
            s.globals = p.globals;
            s.characters[0] = p.character;
            let after = s.characters[0].state().unwrap();
            for field in [
                "inventory",
                "sort_lock",
                "durability",
                "personal_cargo_items",
            ] {
                assert_eq!(after[field], state[field]);
            }
        }
    }
    #[test]
    fn expedition_account_cargo_roundtrip() {
        use crate::campaign86::expedition::{CAP, ITEM};
        if !crate::campaign86::single_awakening() {
            return;
        }
        let mut s = crate::ordinary_hell::tests::fixture(json!([[121, ITEM, 5]]));
        let mut state = s.characters[0].state().unwrap();
        state["personal_cargo_items"] = json!([[0, 3027, 50]]);
        s.characters[0].state_json = state.to_string();
        let row = &s.characters[0];
        s.globals["AccountCargoCapacity"][&row.account_id] = json!(32);
        let now = 1798300000;
        let deposit = PersonalRequest {
            source: 0,
            source_slot: 121,
            destination: 12,
            target: 0,
            count: 5,
            item: ITEM as u32,
        };
        assert!(
            plan(
                &s,
                row,
                PersonalRequest {
                    count: CAP as u32 + 1,
                    ..deposit
                },
                now
            )
            .unwrap()
            .is_none()
        );
        let p = plan(&s, row, deposit, now).unwrap().unwrap();
        s.globals = p.globals;
        s.characters[0] = p.character;
        let mut wire = [0; 28];
        wire[0] = 12;
        wire[11] = 12;
        wire[3..7].copy_from_slice(&(ITEM as u32).to_le_bytes());
        wire[7] = 5;
        wire[12] = 31;
        let slide = parse_request(&wire).unwrap();
        let shifted = reposition(&s, &s.characters[0], slide, now)
            .unwrap()
            .unwrap();
        assert_eq!(shifted.character, s.characters[0]);
        s.globals = shifted.globals;
        assert!(
            reposition(&s, &s.characters[0], slide, now)
                .unwrap()
                .is_none()
        );
        let out = plan(
            &s,
            &s.characters[0],
            PersonalRequest {
                source: 12,
                source_slot: 31,
                destination: 0,
                target: 122,
                ..deposit
            },
            now,
        )
        .unwrap()
        .unwrap();
        let state = out.character.state().unwrap();
        assert_eq!(state["inventory"], json!([[122, ITEM, 5]]));
        assert_eq!(state["personal_cargo_items"], json!([[0, 3027, 50]]));
        assert_eq!(
            account_cargo::account_snapshot(&out.globals, "pillar").unwrap()["Items"],
            json!([])
        );
    }
    #[test]
    fn relocated_attributes_keep_unrelated_original_order() {
        let original = json!({"equipment_craft":{"25":{"Item":14000,"Upgrade":2},"27":{"Item":27000},"28":{"Item":14000}}});
        let mut next = original.clone();
        assert!(crate::personal_cargo::move_gear_attributes(
            &original, &mut next, 25, 131075, 1800000000
        ));
        let attrs = next["equipment_craft"].as_object().unwrap();
        assert_eq!(
            attrs.keys().map(String::as_str).collect::<Vec<_>>(),
            vec!["27", "28", "131075"]
        );
        assert_eq!(attrs["131075"], original["equipment_craft"]["25"]);
    }

    #[test]
    fn exact_source_and_empty_target_are_mandatory() {
        for item in [1107, 1113] {
            assert!(shared_recovery(item));
            assert!(deposit_binding(item));
            assert_eq!(plain_range(item), Some(65));
            assert_eq!(crate::period_inventory::classify(item), 0);
            assert!(!redirect_material(item));
        }
        assert!(!deposit_binding(8474));
        assert!(plain_range(8474).is_none());
        let original = json!({"inventory":[[25,14000,1]],"personal_cargo_items":[],
            "durability":{"25":11},"equipment_craft":{"25":{"Item":14000,"Upgrade":2}}});
        let account = json!({"Capacity":8,"Gold":0,"Items":[]});
        assert!(ordinary_shared_gear_safe(
            &original,
            &account,
            (25, 14000, 1),
            true,
            3
        ));
        assert!(!ordinary_shared_gear_safe(
            &original,
            &account,
            (25, 14000, 2),
            true,
            3
        ));
        assert!(!ordinary_shared_gear_safe(
            &original,
            &account,
            (25, 10416, 1),
            true,
            3
        ));
        for (key, value) in [
            (
                "equipment_craft",
                json!({"25":{"Item":14000,"BoundByWear":true}}),
            ),
            ("adventure_item_expiry", json!({"25":[14000,1900000000]})),
            ("unknown_slot_metadata", json!({"25":{"opaque":true}})),
            ("durability", json!({"25":11,"131075":10})),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            assert!(
                !ordinary_shared_gear_safe(&bad, &account, (25, 14000, 1), true, 3),
                "{key}"
            );
        }
    }
}
