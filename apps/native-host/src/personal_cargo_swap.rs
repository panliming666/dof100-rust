//! Personal-cargo C19 2 -> 2, added by C# dev c1a8d2be.
//! This changes positions only: it neither merges stacks nor receives items.
use crate::{
    personal_cargo::{PersonalMoveResult, cargo_capacity, personal_cargo_body, rows},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct SwapRequest {
    pub source: u16,
    pub target: u16,
    pub item: u32,
    pub destination_item: u32,
    pub count: u32,
}

pub fn parse_request(body: &[u8]) -> Option<SwapRequest> {
    if body.len() != 28 || body[0] != 2 || body[11] != 2 {
        return None;
    }
    Some(SwapRequest {
        source: u16::from_le_bytes(body[1..3].try_into().ok()?),
        target: u16::from_le_bytes(body[12..14].try_into().ok()?),
        item: u32::from_le_bytes(body[3..7].try_into().ok()?),
        destination_item: u32::from_le_bytes(body[14..18].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// MoveSortedAttributes, including clearing stale metadata at an empty target.
/// Only the four source maps move; lock maps and unknown fields stay in place.
fn move_attributes(next: &mut Value, mapping: &[(i32, i32)]) -> Result<bool, StoreError> {
    for &(_, target) in mapping {
        if mapping.iter().any(|(source, _)| *source == target) {
            continue;
        }
        for name in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            let Some(value) = next.get_mut(name).filter(|v| !v.is_null()) else {
                continue;
            };
            let Some(map) = value.as_object_mut() else {
                return Ok(false);
            };
            // Cargo canonical keys cannot be legacy worn bag positions.
            if map.get(&target.to_string()).is_some_and(|v| !v.is_null()) {
                map.shift_remove(&target.to_string());
            }
        }
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(value) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object_mut() else {
            return Ok(false);
        };
        let original: Vec<_> = mapping
            .iter()
            .map(|(source, _)| {
                map.get(&source.to_string())
                    .filter(|v| !v.is_null())
                    .cloned()
            })
            .collect();
        for (source, _) in mapping {
            map.shift_remove(&source.to_string());
        }
        for ((_, target), value) in mapping.iter().zip(original) {
            if let Some(value) = value {
                map.insert(target.to_string(), value);
            }
        }
    }
    Ok(true)
}

fn move_expiry(
    row: &CharacterRecord,
    next: &mut Value,
    mapping: &[(i32, i32)],
) -> Result<(), StoreError> {
    const KEY: &str = "adventure_item_expiry";
    // The source checks the literal string before parsing the old document.
    if !row.state_json.contains(KEY) && !next.to_string().contains(KEY) {
        return Ok(());
    }
    let before = row.state()?;
    if next.get(KEY).is_none_or(Value::is_null) {
        next[KEY] = json!({});
    }
    let after = next[KEY].as_object_mut().ok_or_else(invalid)?;
    for (source, _) in mapping {
        after.shift_remove(&source.to_string());
    }
    for (source, target) in mapping {
        if let Some(value) = before[KEY].get(source.to_string()).filter(|v| !v.is_null()) {
            after.insert(target.to_string(), value.clone());
        } else {
            after.shift_remove(&target.to_string());
        }
    }
    if after.is_empty() {
        next.as_object_mut().ok_or_else(invalid)?.shift_remove(KEY);
    }
    Ok(())
}

/// Source SwapCargoSlots uses the visible cargo rows and preserves their order.
/// Expired rows are omitted by GetPersonalCargo; period stamps are not renewed.
pub fn plan(
    row: &CharacterRecord,
    request: SwapRequest,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let state = row.state()?;
    in_capacity(row, request, now, cargo_capacity(&state))
}

pub(crate) fn in_capacity(
    row: &CharacterRecord,
    request: SwapRequest,
    now: i64,
    capacity: u16,
) -> Result<Option<CharacterRecord>, StoreError> {
    let state = row.state()?;
    if request.source == request.target || request.source >= capacity || request.target >= capacity
    {
        return Ok(None);
    }
    let cargo = rows(&state, now)?;
    let mut used = BTreeSet::new();
    if cargo
        .iter()
        .any(|r| r.0 < 0 || r.0 >= i32::from(capacity) || r.2 <= 0 || !used.insert(r.0))
    {
        return Ok(None);
    }
    let source = cargo
        .iter()
        .find(|r| r.0 == i32::from(request.source))
        .copied()
        .unwrap_or_default();
    let target = cargo
        .iter()
        .find(|r| r.0 == i32::from(request.target))
        .copied()
        .unwrap_or_default();
    let expected = |item| if item == u32::MAX { 0 } else { i64::from(item) };
    if source.1 != expected(request.item)
        || target.1 != expected(request.destination_item)
        || source.1 == 0 && target.1 == 0
        || request.count != 0 && i64::from(request.count) != source.2
        || crate::tutorial_flags::locked(&state, 131072 + i32::from(request.source))
        || crate::tutorial_flags::locked(&state, 131072 + i32::from(request.target))
    {
        return Ok(None);
    }
    let swap = |slot| {
        if slot == i32::from(request.source) {
            i32::from(request.target)
        } else if slot == i32::from(request.target) {
            i32::from(request.source)
        } else {
            slot
        }
    };
    let mapping: Vec<_> = cargo
        .iter()
        .map(|r| (131072 + r.0, 131072 + swap(r.0)))
        .collect();
    let mut next = state;
    next["personal_cargo_items"] = json!(
        cargo
            .iter()
            .map(|r| (swap(r.0), r.1, r.2))
            .collect::<Vec<_>>()
    );
    if !move_attributes(&mut next, &mapping)? {
        return Ok(None);
    }
    move_expiry(row, &mut next, &mapping)?;
    next = crate::skill_switch_projection::prune_missing_on_commit(row, &next, now)?;
    let mut saved = row.clone();
    saved.state_json = next.to_string();
    Ok(Some(saved))
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

/// `selected` is the old logical Source view. The returned prepared character
/// remains physical, matching the host's existing warehouse adoption contract.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    phase: &str,
    current_owner: bool,
    request: SwapRequest,
    now: i64,
) -> Result<PersonalMoveResult, StoreError> {
    let reject = || {
        let mut body = vec![0, 2, 0, 2, 2];
        body.extend(request.item.to_le_bytes());
        PersonalMoveResult {
            prepared: None,
            packets: vec![packet(1, 19, body)],
        }
    };
    let Some(selected) = selected.filter(|_| phase == "Town" && current_owner) else {
        return Ok(reject());
    };
    let snapshot: NativeAccountSnapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)? {
        return Ok(reject());
    }
    let fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?;
    if !requested.is_some_and(|old| {
        old.row.id == selected.id
            && old.row.account_id == selected.account_id
            && old.fixed_revision == fixed_revision
    }) {
        return Ok(reject());
    }
    let Some(candidate) = plan(selected, request, now)? else {
        return Ok(reject());
    };
    let candidate = crate::selection_switch::source_selected_physical(&snapshot, &candidate)?;
    let prepared = match store.save_native_character_no_cera_delta_stage(&snapshot, &candidate) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject()),
    };
    let logical =
        crate::selection_switch::source_selected_runtime(&prepared.snapshot, &prepared.character)?;
    let mut ack = vec![1, 2];
    ack.extend(request.source.to_le_bytes());
    ack.extend(request.count.to_le_bytes());
    ack.push(2);
    ack.extend(request.target.to_le_bytes());
    let mut packets = vec![
        packet(1, 19, ack),
        packet(0, 13, personal_cargo_body(&logical, now)?),
    ];
    packets.extend(crate::bag_protection::cargo_pins(&logical, now)?);
    Ok(PersonalMoveResult {
        prepared: Some(prepared),
        packets,
    })
}
