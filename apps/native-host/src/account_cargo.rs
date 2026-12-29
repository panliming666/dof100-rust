//! Account-owned cargo snapshots and their original read-only character view.
use crate::{
    personal_cargo::{core_row, rows},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde_json::{Value, json};

const ATTRIBUTES: [&str; 5] = [
    "unsealed",
    "durability",
    "equipment_craft",
    "change_ability",
    "adventure_item_expiry",
];
const STAMPS: [&str; 6] = [
    "spirit_stone_cargo_week",
    "raid_ticket_cargo_week",
    "pc_room_cargo_day",
    "special_item_cargo_week",
    "monday_shop_cargo_week",
    "cash_item_cargo_month",
];

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn owner_value<'a>(
    globals: &'a Value,
    field: &str,
    account: &str,
) -> Result<Option<&'a Value>, StoreError> {
    let globals = globals.as_object().ok_or_else(invalid)?;
    match globals.get(field) {
        None => Ok(None),
        Some(values) => Ok(values.as_object().ok_or_else(invalid)?.get(account)),
    }
}

/// FileDb's account record is JSON text. Its independent capacity dictionary
/// always overrides any old Capacity member inside that text.
pub fn account_snapshot(globals: &Value, account: &str) -> Result<Value, StoreError> {
    let saved = owner_value(globals, "AccountCargoItems", account)?;
    let mut root: Value = match saved {
        Some(value) => {
            serde_json::from_str(value.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?
        }
        None => json!({}),
    };
    let capacity = owner_value(globals, "AccountCargoCapacity", account)?
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let map = root.as_object_mut().ok_or_else(invalid)?;
    map.insert("Capacity".to_owned(), json!(capacity));
    for (name, fallback) in [("Items", json!([])), ("Gold", json!(0))] {
        if map.get(name).is_none_or(Value::is_null) {
            map.insert(name.to_owned(), fallback);
        }
    }
    Ok(root)
}

fn cargo_key(key: &str) -> bool {
    // NumberStyles.Integer accepts these leading/trailing ASCII spaces and
    // an optional sign; retain the original property name when copying it.
    key.trim_matches([' ', '\t', '\n', '\r', '\u{000b}', '\u{000c}'])
        .parse::<i32>()
        .is_ok_and(|n| (131072..196608).contains(&n))
}

/// Replacing the virtual cargo never changes the owner's real personal cargo,
/// ordinary inventory, worn attributes, or any account's persistent record.
pub fn virtual_row(
    owner: &CharacterRecord,
    snapshot: &Value,
) -> Result<CharacterRecord, StoreError> {
    let snapshot = snapshot.as_object().ok_or_else(invalid)?;
    let mut state = owner.state()?;
    let root = state.as_object_mut().ok_or_else(invalid)?;
    root.insert(
        "personal_cargo_items".to_owned(),
        snapshot
            .get("Items")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!([])),
    );
    for key in STAMPS {
        if let Some(value) = snapshot
            .get(key)
            .filter(|v| !v.is_null() && !v.is_array() && !v.is_object())
        {
            root.insert(key.to_owned(), value.clone());
        } else {
            root.remove(key);
        }
    }
    let saved = snapshot.get("Attributes").and_then(Value::as_object);
    for key in ATTRIBUTES {
        let mut attributes = root
            .get(key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        attributes.retain(|key, _| !cargo_key(key));
        if let Some(values) = saved.and_then(|v| v.get(key)).and_then(Value::as_object) {
            for (name, value) in values.iter().filter(|(name, _)| cargo_key(name)) {
                attributes.insert(name.clone(), value.clone());
            }
        }
        root.insert(key.to_owned(), Value::Object(attributes));
    }
    let mut row = owner.clone();
    row.state_json = state.to_string();
    Ok(row)
}

/// Original container12: capacity, independent account gold, then core rows.
/// This packet has no personal-cargo trailing byte.
pub fn snapshot_body(
    owner: &CharacterRecord,
    snapshot: &Value,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let capacity = snapshot
        .get("Capacity")
        .filter(|v| !v.is_null())
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let gold = snapshot
        .get("Gold")
        .filter(|v| !v.is_null())
        .map_or(Some(0), Value::as_i64)
        .ok_or_else(invalid)?;
    let row = virtual_row(owner, snapshot)?;
    let state = row.state()?;
    let mut items = rows(&state, now)?;
    items.sort_by_key(|i| i.0);
    let mut body = vec![12];
    body.extend((capacity as u16).to_le_bytes());
    body.extend((gold as u32).to_le_bytes());
    body.extend((items.len() as u16).to_le_bytes());
    for (slot, item, count) in items {
        body.extend(core_row(&state, slot, item, count)?);
    }
    Ok(body)
}

pub fn account_cargo_body(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    if owner.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let cargo = account_snapshot(&snapshot.globals, &snapshot.account.id)?;
    snapshot_body(owner, &cargo, now)
}

/// The fields participating in the original virtual cargo attribute mapping.
pub fn attribute_fields() -> &'static [&'static str] {
    &ATTRIBUTES
}

/// The independent period receipts copied from the shared cargo snapshot.
pub fn stamp_fields() -> &'static [&'static str] {
    &STAMPS
}

/// Original C305 and C306: gold/colourless-cube charge and capacity update
/// share the character/world save. C64 cash expansion remains separate.
pub struct CapacityPlan {
    pub character: CharacterRecord,
    pub globals: Value,
}
fn wallet(state: &Value, key: &str) -> i64 {
    state[key]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .map_or(0, |n| i64::from(n.max(0)))
}
pub fn plan_capacity(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    opcode: u16,
    now: i64,
) -> Result<Option<CapacityPlan>, StoreError> {
    if row.account_id != snapshot.account.id || row.level < 60 {
        return Ok(None);
    }
    let before = account_snapshot(&snapshot.globals, &row.account_id)?;
    let capacity = before["Capacity"].as_i64().ok_or_else(invalid)?;
    let (after, gold_cost, material) = match (opcode, capacity) {
        (305, 0) => (1, 100_000, 0),
        (306, 1) => (8, 2_000_000, 0),
        (306, 16) => (24, 0, 4_000),
        (306, 24) => (32, 0, 4_000),
        _ => return Ok(None),
    };
    plan_capacity_change(
        snapshot,
        row,
        CapacityChange {
            before: capacity,
            after,
            gold_cost,
            cera_cost: 0,
            material,
        },
        now,
    )
}

pub(crate) struct CapacityChange {
    pub before: i64,
    pub after: i64,
    pub gold_cost: i64,
    pub cera_cost: i64,
    pub material: i64,
}

pub(crate) fn plan_capacity_change(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    change: CapacityChange,
    now: i64,
) -> Result<Option<CapacityPlan>, StoreError> {
    if row.account_id != snapshot.account.id || row.level < 60 {
        return Ok(None);
    }
    let CapacityChange {
        before,
        after,
        gold_cost,
        cera_cost,
        material,
    } = change;
    if account_snapshot(&snapshot.globals, &row.account_id)?["Capacity"].as_i64() != Some(before) {
        return Ok(None);
    }
    let physical = row.state()?;
    let gold = wallet(&physical, "gold");
    let cera = wallet(&physical, "cera");
    if gold < gold_cost || cera < cera_cost {
        return Ok(None);
    }
    let legacy_fixed = crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id);
    if legacy_fixed {
        // Never consume a blocked archive's original fixed material or
        // manufacture a shared pool. This narrow source gold-only admission
        // also requires an established account Cera wallet and matching
        // physical role mirrors; other legacy wallets still need source audit.
        if material != 0 || cera_cost != 0 || !crate::legacy_fixed::eligible_row(snapshot, row)? {
            return Ok(None);
        }
        let Some(cera) = snapshot.globals["AccountCera"][&row.account_id]
            .as_i64()
            .filter(|value| (0..=i64::from(i32::MAX)).contains(value))
        else {
            return Ok(None);
        };
        for member in &snapshot.characters {
            let state = member.state()?;
            let actual = match state.get("cera") {
                None | Some(Value::Null) => 0,
                Some(value) => {
                    let Some(value) = value
                        .as_i64()
                        .filter(|value| (0..=i64::from(i32::MAX)).contains(value))
                    else {
                        return Ok(None);
                    };
                    value
                }
            };
            if actual != cera {
                return Ok(None);
            }
        }
    }
    let projected = crate::selection_switch::commit_view(snapshot, row)?;
    let mut bag = crate::tutorial_flags::inventory(&projected, now);
    let mut globals = snapshot.globals.clone();
    if material > 0 {
        let pool = globals["AccountFixedMaterials"][&row.account_id]
            .as_object_mut()
            .ok_or_else(invalid)?;
        let revision = pool["Revision"].as_i64().ok_or_else(invalid)?;
        let counts = pool
            .get_mut("Counts")
            .and_then(Value::as_array_mut)
            .ok_or_else(invalid)?;
        let held = counts.get(4).and_then(Value::as_i64).ok_or_else(invalid)?;
        if held < material || crate::tutorial_flags::locked(&projected, 367) {
            return Ok(None);
        }
        // All valid original account-fixed 3037 positions project as one 367 cell.
        if bag.iter().filter(|r| r.0 == 367).count() != 1 {
            return Ok(None);
        }
        let Some(index) = bag.iter().position(|r| *r == (367, 3037, held)) else {
            return Ok(None);
        };
        bag[index].2 -= material;
        if bag[index].2 == 0 {
            bag.remove(index);
        }
        counts[4] = json!(held - material);
        pool.insert(
            "Revision".to_owned(),
            json!(revision.checked_add(1).ok_or_else(invalid)?),
        );
    }
    // Original ChangeAccountCargo always invokes WithInventory, WithGold,
    // WithCera even when there is no material or Cera charge.
    let mut next = crate::period_inventory::write_effective_inventory(&projected, &bag, now)?;
    next["gold"] = json!(gold - gold_cost);
    next["cera"] = json!(cera - cera_cost);
    let mut before_view = row.clone();
    // With a positive shared pool the Source logical row already contains
    // its transient fixed cells; otherwise preserve the literal-key gate.
    let has_pool = if legacy_fixed {
        false
    } else {
        snapshot.globals["AccountFixedMaterials"][&row.account_id]["Counts"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .any(|n| n.as_i64().is_some_and(|v| v > 0))
    };
    if has_pool {
        before_view.state_json = projected.to_string();
    }
    let mut next =
        crate::skill_switch_projection::prune_missing_on_commit(&before_view, &next, now)?;
    if !legacy_fixed && let Some(rows) = next["inventory"].as_array_mut() {
        rows.retain(|r| {
            !r.get(0)
                .and_then(Value::as_i64)
                .is_some_and(|slot| (363..=374).contains(&slot))
        });
    }
    let capacities = globals
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("AccountCargoCapacity")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    capacities.insert(row.account_id.clone(), json!(after));
    let mut character = row.clone();
    character.state_json = next.to_string();
    crate::legacy_fixed::preserve_globals(&snapshot.globals, &globals)?;
    crate::legacy_fixed::preserve_row(&snapshot.globals, row, &character)?;
    Ok(Some(CapacityPlan { character, globals }))
}

pub struct CapacityResult {
    pub prepared: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<crate::town_entry::EntryPacket>,
}
pub fn execute_capacity(
    store: &crate::store::NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    phase: &str,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<CapacityResult, StoreError> {
    use crate::town_entry::EntryPacket;
    let packet = |class, op, body| EntryPacket {
        class,
        opcode: op,
        body,
        compressed: false,
    };
    let reject = || CapacityResult {
        prepared: None,
        packets: vec![packet(1, opcode, vec![0, 20, 0])],
    };
    if !body.is_empty() || phase != "Town" || !matches!(opcode, 305 | 306) {
        return Ok(reject());
    }
    let Some(selected) = selected else {
        return Ok(reject());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| *r == selected) else {
        return Ok(reject());
    };
    // C# Selected includes a hidden fixed-material version, even for
    // gold-only capacity changes. Never re-authorize from fresh SQL alone.
    let current_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?;
    if !requested.is_some_and(|old| {
        old.row.id == row.id
            && old.row.account_id == row.account_id
            && old.fixed_revision == current_revision
    }) {
        return Ok(reject());
    }
    let plan = match plan_capacity(&snapshot, row, opcode, now) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(error) => return Err(error),
    };
    // The original no-Cera-delta capacity commit still reconciles historical
    // wallets in the same durable world transaction. A separately admitted
    // isolated legacy gold-only plan must retain its existing guard and mode.
    let saved = if crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id) {
        store.save_native_world_stage(&snapshot, &plan.character, &plan.globals, true)
    } else {
        store.save_native_account_capacity_stage(&snapshot, &plan.character, &plan.globals)
    };
    let prepared = match saved {
        Ok(saved) => saved,
        Err(_) => return Ok(reject()),
    };
    let bag = crate::inventory::main_bag_body(&prepared.snapshot, &prepared.character, now)?;
    let cargo = account_cargo_body(&prepared.snapshot, &prepared.character, now)?;
    Ok(CapacityResult {
        prepared: Some(prepared),
        packets: vec![
            packet(1, opcode, vec![1]),
            packet(0, 13, bag),
            packet(0, 13, cargo),
        ],
    })
}

pub fn publish_capacity<E>(
    result: CapacityResult,
    adopt: impl FnOnce(crate::store::PreparedSessionCommand),
    mut send: impl FnMut(crate::town_entry::EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    if let Some(saved) = result.prepared {
        adopt(saved);
    }
    for packet in result.packets {
        send(packet)?;
    }
    Ok(())
}
