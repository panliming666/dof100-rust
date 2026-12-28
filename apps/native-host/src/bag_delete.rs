//! Original C18 bag deletion. The source resolves a fresh owned role before
//! mutating it. Active-dungeon paid cubes are returned only after the real
//! debit has committed; the host owns the one-use C38 receipt.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    reason: u32,
    slot: i32,
    item: u32,
    count: u32,
}
#[derive(Debug, PartialEq, Eq)]
struct Request {
    container: u32,
    rows: Vec<Line>,
}
fn varint(body: &[u8], offset: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for shift in (0..=28).step_by(7) {
        let byte = *body.get(*offset)?;
        *offset += 1;
        value |= u32::from(byte & 127).wrapping_shl(shift);
        if byte & 128 == 0 {
            return Some(value);
        }
    }
    None
}
fn put_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 128 {
        out.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    out.push(value as u8);
}
fn field(out: &mut Vec<u8>, tag: u8, value: u32) {
    out.push(tag << 3);
    put_varint(out, value);
}
fn parse(body: &[u8]) -> Result<Request, u32> {
    let mut container = 0;
    if body.len() < 5
        || u32::from_le_bytes(body[..4].try_into().expect("checked C18 length")) as usize
            != body.len() - 5
        || !matches!(body.last().copied(), Some(0 | 1))
    {
        return Err(container);
    }
    let mut offset = 4;
    let end = body.len() - 1;
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    let mut has_field4 = false;
    while offset < end {
        let tag = varint(body, &mut offset).ok_or(container)?;
        match tag {
            16 => container = varint(body, &mut offset).ok_or(container)?,
            26 => {
                let len = varint(body, &mut offset).ok_or(container)? as usize;
                let row_end = offset
                    .checked_add(len)
                    .filter(|v| *v <= end)
                    .ok_or(container)?;
                let mut cells = [None; 4];
                while offset < row_end {
                    let tag = varint(body, &mut offset).ok_or(container)?;
                    if tag & 7 != 0 {
                        return Err(container);
                    }
                    let value = varint(body, &mut offset).ok_or(container)?;
                    let i = (tag >> 3)
                        .checked_sub(1)
                        .filter(|v| *v < 4)
                        .ok_or(container)?;
                    cells[i as usize] = Some(value);
                }
                let [Some(reason), Some(slot), Some(item), Some(count)] = cells else {
                    return Err(container);
                };
                if item == 0 || count == 0 || !seen.insert(slot as i32) {
                    return Err(container);
                }
                rows.push(Line {
                    reason,
                    slot: slot as i32,
                    item,
                    count,
                });
            }
            32 => {
                if varint(body, &mut offset) != Some(0) {
                    return Err(container);
                }
                has_field4 = true;
            }
            _ => return Err(container),
        }
    }
    if rows.is_empty() || rows.len() > 100 || !has_field4 {
        return Err(container);
    }
    Ok(Request { container, rows })
}
fn failure(container: u32, error: u16) -> Vec<u8> {
    let mut proto = Vec::new();
    field(&mut proto, 1, container);
    field(&mut proto, 3, u32::from(error));
    let mut body = vec![0];
    body.extend(error.to_le_bytes());
    body.extend((proto.len() as u32).to_le_bytes());
    body.extend(proto);
    body
}
fn success(request: &Request) -> Vec<u8> {
    let mut proto = Vec::new();
    field(&mut proto, 1, request.container);
    for line in &request.rows {
        let mut row = Vec::new();
        field(&mut row, 1, line.slot as u32);
        field(&mut row, 2, line.count);
        field(&mut row, 3, line.reason);
        proto.push(18);
        put_varint(&mut proto, row.len() as u32);
        proto.extend(row);
    }
    field(&mut proto, 3, 0);
    let mut body = vec![1];
    body.extend((proto.len() as u32).to_le_bytes());
    body.extend(proto);
    body
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn pool<'a>(snapshot: &'a NativeAccountSnapshot, owner: &str) -> Result<&'a Value, StoreError> {
    if snapshot.account.id != owner
        || snapshot
            .globals
            .get("AccountFixedMaterialBlocks")
            .and_then(|v| v.get(owner))
            .is_some()
    {
        return Err(invalid());
    }
    let pool = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(owner))
        .ok_or_else(invalid)?;
    if pool["Version"].as_i64() != Some(1)
        || pool["Revision"].as_i64().is_none_or(|v| v < 0)
        || pool["Counts"].as_array().is_none_or(|r| {
            r.len() != 12
                || r.iter().any(|v| {
                    v.as_i64()
                        .is_none_or(|n| !(0..=i64::from(i32::MAX)).contains(&n))
                })
        })
    {
        return Err(invalid());
    }
    Ok(pool)
}
/// This operation can only lower the authoritative current owner's existing
/// twelve fixed balances. Revisions advance once, never once per row.
pub(crate) fn remaining_globals(
    snapshot: &NativeAccountSnapshot,
    owner: &str,
    remaining: &[i64; 12],
) -> Result<Value, StoreError> {
    let old = pool(snapshot, owner)?;
    let mut globals = snapshot.globals.clone();
    let existing = old["Counts"].as_array().ok_or_else(invalid)?;
    let mut touched = false;
    for (i, value) in remaining.iter().enumerate() {
        let previous = existing[i].as_i64().ok_or_else(invalid)?;
        if *value < 0 || *value > previous {
            return Err(invalid());
        }
        touched |= *value != previous;
    }
    if touched {
        globals["AccountFixedMaterials"][owner]["Counts"] = json!(remaining);
        globals["AccountFixedMaterials"][owner]["Revision"] = json!(
            old["Revision"]
                .as_i64()
                .and_then(|n| n.checked_add(1))
                .ok_or_else(invalid)?
        );
    }
    Ok(globals)
}
fn fixed_counts(state: &Value) -> Result<[i64; 12], StoreError> {
    let mut counts = [0; 12];
    let mut occupied = BTreeSet::new();
    let Some(rows) = state.get("inventory").filter(|v| !v.is_null()) else {
        return Ok(counts);
    };
    for cells in rows
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter_map(Value::as_array)
    {
        let Some(item) = cells.get(1).and_then(Value::as_i64) else {
            continue;
        };
        if let Some(i) = SharedMaterialKind::ALL
            .iter()
            .position(|k| i64::from(k.item()) == item)
        {
            if cells.len() != 3 || cells[0].as_i64() != Some(363 + i as i64) || !occupied.insert(i)
            {
                return Err(invalid());
            }
            counts[i] = cells[2]
                .as_i64()
                .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
                .ok_or_else(invalid)?;
        }
    }
    Ok(counts)
}
fn clear_slot(state: &mut Value, slot: i32) -> bool {
    let key = slot.to_string();
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(value) = state.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object_mut() else {
            return false;
        };
        if map.get(&key).is_some_and(|v| !v.is_null()) {
            map.shift_remove(&key);
        }
    }
    true
}
/// JsonObject removes keys without moving any surviving keys. Preserve raw
/// insertion order through the source's period/expiry and switch operations.
fn preserve_order(before: &Value, after: &mut Value) {
    if let (Some(old), Some(new)) = (before.as_object(), after.as_object_mut()) {
        let mut ordered = serde_json::Map::new();
        for (key, previous) in old {
            if let Some(mut value) = new.shift_remove(key) {
                preserve_order(previous, &mut value);
                ordered.insert(key.clone(), value);
            }
        }
        ordered.append(new);
        *new = ordered;
    }
}
// Protect existing gear deletion from loss of opaque or mixed instance data.
// 20195 is the precise old source-tested legacy C18 template, not an
// admission of its whole rarity group.
fn ordinary_delete_instance_safe(state: &Value, slot: i32, item: i64, count: i64) -> bool {
    let legacy = item == 20195;
    if (!legacy && crate::ordinary_armor_catalog::lookup(item).is_none())
        || count != 1
        || !crate::personal_cargo_sort::exact_triple(state, false, (slot, item, count))
        || !crate::main_bag_moves::gear_positions_known(state, &[slot])
    {
        return false;
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return false;
        }
    }
    let key = slot.to_string();
    if state["adventure_item_expiry"]
        .get(&key)
        .is_some_and(|v| !v.is_null())
    {
        return false;
    }
    if let Some(craft) = state["equipment_craft"].get(&key).filter(|v| !v.is_null())
        && (craft["Item"].as_i64() != Some(item)
            || !craft["Fusion"].is_null()
            || ["Myth", "Gems"].iter().any(|name| {
                craft
                    .get(*name)
                    .is_some_and(|v| !v.is_null() && v.as_str() != Some(""))
            })
            || craft
                .get("Emblems")
                .is_some_and(|v| !v.is_null() && !v.as_array().is_some_and(Vec::is_empty))
            || [
                "GrowthUntil",
                "PrivilegeLease",
                "Reinforce11",
                "Reinforce12",
            ]
            .iter()
            .any(|name| {
                craft
                    .get(*name)
                    .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
            })
            || [
                "PurifiedSoul",
                "Inherited",
                "BoundByWear",
                "NoDisassembly",
                "NoEpicExchange",
            ]
            .iter()
            .any(|name| {
                craft
                    .get(*name)
                    .is_some_and(|v| !v.is_null() && v.as_bool() != Some(false))
            })
            || craft.as_object().is_none_or(|m| {
                m.keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "Item"
                            | "Type"
                            | "Value"
                            | "Upgrade"
                            | "Quality"
                            | "Myth"
                            | "Gems"
                            | "Emblems"
                            | "EnchantCard"
                            | "EnchantStage"
                            | "Forge"
                            | "NoDisassembly"
                            | "NoEpicExchange"
                            | "GrowthUntil"
                            | "PurifiedSoul"
                            | "Reinforce11"
                            | "Reinforce12"
                            | "PrivilegeLease"
                            | "Inherited"
                            | "BoundByWear"
                            | "Fusion"
                    )
                })
            }))
    {
        return false;
    }
    if let Some(change) = state["change_ability"].get(&key).filter(|v| !v.is_null())
        && !(change.as_array().is_some_and(|v| {
            v.len() == 2 && v[0].as_i64() == Some(item) && v[1].as_u64().is_some()
        }) || legacy && change.as_object().is_some_and(serde_json::Map::is_empty))
    {
        return false;
    }
    if let Some(seal) = state["unsealed"].get(&key).filter(|v| !v.is_null())
        && !(seal.as_object().is_some_and(|m| {
            m.keys()
                .all(|k| matches!(k.as_str(), "count" | "ids" | "w1" | "w2"))
        }) || legacy && seal.as_array().is_some_and(Vec::is_empty))
    {
        return false;
    }
    true
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    request: &Request,
    now: i64,
) -> Result<Option<(CharacterRecord, [i64; 12])>, StoreError> {
    let logical = crate::selection_switch::source_selected_runtime(snapshot, before)?;
    let original = logical.state()?;
    let mut state = original.clone();
    let mut bag = crate::period_inventory::effective_inventory(&state, now);
    for line in &request.rows {
        if !(3..=i32::from(u16::MAX)).contains(&line.slot)
            || line.count > i32::MAX as u32
            || crate::tutorial_flags::locked(&state, line.slot)
            || bag.iter().filter(|r| r.0 == line.slot).count() != 1
            || ((9..=64).contains(&line.slot)
                && !state["equipment_craft"][line.slot.to_string()]["Fusion"].is_null())
        {
            return Ok(None);
        }
        let Some(index) = bag.iter().position(|r| {
            r.0 == line.slot && r.1 == i64::from(line.item) && r.2 >= i64::from(line.count)
        }) else {
            return Ok(None);
        };
        let (slot, item, count) = bag[index];
        if ((9..=64).contains(&slot)
            || (3..=8).contains(&slot)
                && (item == 20195 || crate::ordinary_armor_catalog::lookup(item).is_some()))
            && (line.count != 1 || !ordinary_delete_instance_safe(&state, slot, item, count))
        {
            return Ok(None);
        }
        bag[index].2 -= i64::from(line.count);
        if bag[index].2 == 0 {
            bag.remove(index);
            if !clear_slot(&mut state, line.slot) {
                return Ok(None);
            }
        }
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    next = crate::skill_switch_projection::prune_missing_on_commit(&logical, &next, now)?;
    preserve_order(&original, &mut next);
    let remaining = fixed_counts(&next)?;
    let old = pool(snapshot, &before.account_id)?;
    // No period or malformed legacy behavior may debit an unrelated fixed
    // amount. Only exactly requested canonical rows authorize a change.
    for (i, kind) in SharedMaterialKind::ALL.iter().enumerate() {
        let previous = old["Counts"][i].as_i64().ok_or_else(invalid)?;
        let requested = request
            .rows
            .iter()
            .find(|l| l.slot == 363 + i as i32 && l.item == kind.item())
            .map_or(0, |l| i64::from(l.count));
        if remaining[i] != previous && remaining[i] != previous - requested {
            return Ok(None);
        }
    }
    let globals = remaining_globals(snapshot, &before.account_id, &remaining)?;
    let mut after = snapshot.clone();
    after.globals = globals;
    crate::selection_story_hunt::physical(&mut next, &after, &before.account_id)?;
    let mut result = before.clone();
    result.state_json = next.to_string();
    // Fail closed before debit if an existing native bag projection cannot
    // represent this saved row. The result is never a fabricated success.
    crate::inventory::main_bag_body(&after, &result, now)?;
    Ok(Some((result, remaining)))
}
fn packet(class: u8, op: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode: op,
        body,
        compressed: false,
    }
}
pub struct DeleteResult {
    pub saved: Option<PreparedSessionCommand>,
    pub paid_skill_cubes: Option<u8>,
    pub packets: Vec<EntryPacket>,
}
fn rejected(container: u32, error: u16) -> DeleteResult {
    DeleteResult {
        saved: None,
        paid_skill_cubes: None,
        packets: vec![packet(1, 18, failure(container, error))],
    }
}
pub struct Context {
    pub current_owner: bool,
    pub active_skill_payment_context: bool,
    pub now: i64,
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
) -> Result<DeleteResult, StoreError> {
    let Some(selected) = selected.filter(|_| context.current_owner) else {
        return Ok(rejected(0, 20));
    };
    let request = match parse(body) {
        Ok(r) => r,
        Err(container) => return Ok(rejected(container, 19)),
    };
    if request.container != 0 {
        return Ok(rejected(request.container, 19));
    }
    let paid_skill_cubes = context
        .active_skill_payment_context
        .then(|| {
            request
                .rows
                .iter()
                .find(|l| {
                    l.reason == 2 && l.slot == 367 && l.item == 3037 && (1..=15).contains(&l.count)
                })
                .map(|l| l.count as u8)
        })
        .flatten();
    // Fresh current row, not stale Selected state: exactly the source C18
    // FindCharacter/read-before-delete boundary.
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(rejected(0, 19));
        }
        Err(e) => return Err(e),
    };
    let Some(before) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(rejected(0, 19));
    };
    let (next, remaining) = match plan(&snapshot, before, &request, context.now) {
        Ok(Some(p)) => p,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(rejected(0, 19)),
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_bag_delete_stage(&snapshot, &next, &remaining) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(rejected(0, 19));
        }
        Err(e) => return Err(e),
    };
    let packets = vec![
        packet(1, 18, success(&request)),
        packet(
            0,
            13,
            crate::inventory::main_bag_body(&saved.snapshot, &saved.character, context.now)?,
        ),
    ];
    Ok(DeleteResult {
        saved: Some(saved),
        paid_skill_cubes,
        packets,
    })
}
/// Called only after the host adopts the committed row; never resend a prefix
/// when a later packet in this one successful deletion fails.
pub fn publish(
    packets: &[EntryPacket],
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in packets {
        send(packet)?;
    }
    Ok(())
}

#[cfg(test)]
mod ordinary_delete_guard_tests {
    use super::*;
    #[test]
    fn exact_owned_ordinary_instance_metadata_boundary() {
        let original = json!({"inventory":[[9,14000,1],[10,14000,1]],"equipment_craft":{"9":{"Item":14000,"Upgrade":2}},
          "durability":{"9":11,"10":12}});
        assert!(ordinary_delete_instance_safe(&original, 9, 14000, 1));
        assert!(!ordinary_delete_instance_safe(&original, 9, 14000, 2));
        assert!(!ordinary_delete_instance_safe(&original, 9, 10416, 1));
        for (name, value) in [
            ("unknown_slot_metadata", json!({"9":{"opaque":1}})),
            (
                "equipment_craft",
                json!({"9":{"Item":14000,"Myth":"unknown"}}),
            ),
            ("change_ability", json!({"9":[20000,65537]})),
            ("adventure_item_expiry", json!({"9":[14000,1900000000]})),
            (
                "inventory",
                json!([[9, 14000, 1, "unknown"], [10, 14000, 1]]),
            ),
        ] {
            let mut bad = original.clone();
            bad[name] = value;
            assert!(!ordinary_delete_instance_safe(&bad, 9, 14000, 1), "{name}");
        }
    }
}
