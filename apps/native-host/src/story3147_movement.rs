//! Existing ordinary room-load and movement stages for the independently
//! admitted 3147 route. No actor event, reward, quest progression, admission
//! or new transport request is implemented here.
use crate::{
    ordinary3_room::Ordinary3RoomPlan,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use std::collections::BTreeSet;

// Temporary controlled-fixture diagnostic. No record or packet data is emitted.
pub(crate) fn controlled_load_diagnostic(category: &'static str) {
    if std::env::var_os("CN100_CONTROLLED_3147_DIAG").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        eprintln!("NATIVE_CONTROLLED_3147_LOAD_CHECK {category}");
    }
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

fn room_coordinates(runtime: &RoomRuntime) -> Result<Option<[u32; 3]>, StoreError> {
    let layout = crate::story3147_room::layout()?;
    let Some(cell) = usize::try_from(runtime.room)
        .ok()
        .and_then(|index| layout.rooms.get(index))
        .filter(|cell| cell.id == runtime.map_id)
    else {
        return Ok(None);
    };
    Ok(Some([u32::from(cell.x), u32::from(cell.y), cell.id]))
}

/// Check only live room continuity underneath the actual previously admitted
/// entry. A completed coordinate is not inferred from a client or raw row.
pub(super) fn room_history_consistent(runtime: &RoomRuntime) -> Result<bool, StoreError> {
    let layout = crate::story3147_room::layout()?;
    let mut visited = BTreeSet::new();
    for loaded in &runtime.loaded_rooms {
        if !visited.insert(loaded[2])
            || !layout
                .rooms
                .iter()
                .any(|cell| *loaded == [u32::from(cell.x), u32::from(cell.y), cell.id])
        {
            return Ok(false);
        }
    }
    let mut kill_count = 0usize;
    for (map, keys) in &runtime.killed_by_map {
        if !visited.contains(map) || !keys.is_subset(crate::story3147_room::enemy_ids(*map)?) {
            return Ok(false);
        }
        kill_count = kill_count.checked_add(keys.len()).ok_or_else(invalid)?;
    }
    if i32::try_from(kill_count).map_err(|_| invalid())? != runtime.kills {
        return Ok(false);
    }
    if !runtime.room_kills.is_empty()
        && runtime
            .killed_by_map
            .get(&runtime.map_id)
            .is_none_or(|keys| !runtime.room_kills.is_subset(keys))
    {
        return Ok(false);
    }
    Ok(true)
}

/// A normal first load has an actual pending source cell; a repeated load
/// may only repeat one already loaded in this same live entry.
pub(crate) fn loading_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if !crate::story3147_entry::room_scope(snapshot, row, runtime, current_owner)? {
        controlled_load_diagnostic("room-scope-denied");
        return Ok(false);
    }
    if !room_history_consistent(runtime)? {
        controlled_load_diagnostic("room-history-denied");
        return Ok(false);
    }
    let Some(current) = room_coordinates(runtime)? else {
        controlled_load_diagnostic("room-coordinate-denied");
        return Ok(false);
    };
    let loaded = runtime.loaded_rooms.contains(&current);
    let allowed = match runtime.phase.as_str() {
        "DungeonSelect" => match runtime.pending_room {
            Some(pending) => pending == current && !loaded,
            None => loaded,
        },
        "Dungeon" => loaded && runtime.pending_room.is_none() && !runtime.room_load,
        _ => false,
    };
    controlled_load_diagnostic(if allowed {
        "room-loading-allowed"
    } else {
        "room-pending-denied"
    });
    Ok(allowed)
}

/// Check actual already-loaded current room identity before the ordinary
/// movement handler. This is also available to later legitimate combat.
pub(crate) fn loaded_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.phase == "Dungeon" && loading_scope(snapshot, row, runtime, current_owner)?)
}

/// Source ordinary 3147 is a non-layered original story maze. Its door
/// check does not impose a full-room objective from a different quest.
pub(crate) fn plan_move(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<Ordinary3RoomPlan, StoreError> {
    let mut out = Ordinary3RoomPlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: vec![],
    };
    if !loaded_scope(snapshot, row, runtime, current_owner)? {
        out.packets.push(packet(1, 45, vec![0, 20, 0]));
        return Ok(out);
    }
    // Exactly the existing original normal story movement surface.
    if !matches!(body.len(), 64 | 100) || body[10] != 0 {
        return Ok(out);
    }
    let source = crate::story3147_room::layout()?;
    let Some((index, target)) = source
        .rooms
        .iter()
        .enumerate()
        .find(|(_, cell)| cell.x == body[0] && cell.y == body[1] && !cell.layer)
    else {
        return Ok(out);
    };
    if target.id == runtime.map_id {
        return Ok(out);
    }
    if !crate::story3147_room::source_linked(runtime.map_id, target.id)? {
        out.packets.push(packet(1, 45, vec![0, 20, 0]));
        return Ok(out);
    }
    let next = &mut out.runtime;
    next.map_id = target.id;
    next.room = i32::try_from(index).map_err(|_| invalid())?;
    next.room_kills.clear();
    next.phase = "DungeonSelect".to_owned();
    let mut body = crate::story3147_room::room_body(target.id, next.killed_by_map.get(&target.id))?;
    body[0] = target.x;
    body[1] = target.y;
    body[2] = 0;
    let body = crate::ordinary3_room::visit(next, body);
    if !loading_scope(snapshot, row, next, current_owner)? {
        return Err(invalid());
    }
    out.packets.push(packet(1, 45, vec![1]));
    out.packets.push(packet(0, 29, body));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_duplicate_room_coordinate_cannot_substitute_for_actual_history() {
        let layout = crate::story3147_room::layout().unwrap();
        let first = &layout.rooms[0];
        let coordinate = [u32::from(first.x), u32::from(first.y), first.id];
        let viewed = RoomRuntime {
            loaded_rooms: vec![coordinate, coordinate],
            ..RoomRuntime::default()
        };
        assert!(!room_history_consistent(&viewed).unwrap());
    }

    #[test]
    fn actual_source_static_reciprocal_links_do_not_authorize_a_move() {
        let source = crate::story3147_room::layout().unwrap();
        let mut links = 0;
        for here in &source.rooms {
            for there in &source.rooms {
                let linked = crate::story3147_room::source_linked(here.id, there.id).unwrap();
                assert_eq!(
                    linked,
                    crate::story3147_room::source_linked(there.id, here.id).unwrap()
                );
                if linked {
                    assert_ne!(here.id, there.id);
                    links += 1;
                }
            }
        }
        assert_eq!(links, 10);
    }
}
