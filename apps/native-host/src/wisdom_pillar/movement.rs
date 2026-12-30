//! Original ordinary C45 for Wisdom's two surface cells. The frozen run owns
//! the selected boss resource; the client supplies only grid coordinates.
use super::{DUNGEON, entry, initialization, invalid};
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::collections::BTreeSet;

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn map(map: u32) -> Result<&'static Value, StoreError> {
    entry::metadata()?["Maps"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|r| r["Map"].as_u64() == Some(u64::from(map)))
        .ok_or_else(invalid)
}
fn filtered(map_id: u32, kind: u8, killed: Option<&BTreeSet<u32>>) -> Result<Vec<u8>, StoreError> {
    let encoded = map(map_id)?["Bodies"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|b| b["Kind"].as_u64() == Some(u64::from(kind)))
        .and_then(|b| b["Body"].as_str())
        .ok_or_else(invalid)?;
    let bytes = STANDARD.decode(encoded).map_err(|_| invalid())?;
    if bytes.len() < 23 || bytes.len() != 23 + 22 * usize::from(bytes[18]) {
        return Err(invalid());
    }
    let mut next = bytes[..19].to_vec();
    let mut count = 0u8;
    for actor in bytes[19..bytes.len() - 4].chunks_exact(22) {
        let id = u32::from(u16::from_le_bytes([actor[6], actor[7]]));
        if !killed.is_some_and(|k| k.contains(&id)) {
            next.extend(actor);
            count = count.checked_add(1).ok_or_else(invalid)?;
        }
    }
    next[18] = count;
    next.extend(&bytes[bytes.len() - 4..]);
    Ok(next)
}
fn cleared(runtime: &RoomRuntime) -> Result<bool, StoreError> {
    let room = &map(runtime.map_id)?["Room"];
    let enemies = room["Enemies"].as_array().ok_or_else(invalid)?;
    let monsters = room["Monsters"].as_array().ok_or_else(invalid)?;
    Ok(monsters
        .iter()
        .filter(|m| m[4] != 1 && enemies.contains(&m[0]))
        .all(|m| {
            m[0].as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .is_some_and(|id| {
                    runtime
                        .killed_by_map
                        .get(&runtime.map_id)
                        .is_some_and(|k| k.contains(&id))
                })
        }))
}

/// Mutations remain visible when a write fails. In particular Initialized is
/// after successful N1774, PendingRoom before N29, and RoomLoad after N29.
pub fn execute(
    runtime: &mut RoomRuntime,
    row: Option<&CharacterRecord>,
    current_owner: bool,
    body: &[u8],
    now: i64,
    loopback: bool,
    mut publish: impl FnMut(&RoomRuntime, EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    if !current_owner
        || row.is_none()
        || runtime.phase != "Dungeon"
        || runtime.dungeon_id == 0
        || runtime.map_id == 0
    {
        return publish(runtime, packet(1, 45, vec![0, 20, 0]));
    }
    if runtime.dungeon_id != DUNGEON {
        return Err(invalid());
    }
    if body.len() < 2 {
        return Ok(());
    }
    let target = match (body[0], body[1]) {
        (0, 0) => Some((100000221, 0)),
        (1, 0) => Some((100000222, 1)),
        _ => None,
    };
    // Source compares the base cell before substituting the chosen boss map.
    if target == Some((runtime.map_id, runtime.room)) {
        return publish(runtime, packet(1, 45, vec![1]));
    }
    let here = &map(runtime.map_id)?["Room"];
    let adjacent = here["X"]
        .as_i64()
        .zip(here["Y"].as_i64())
        .is_some_and(|(x, y)| (x - i64::from(body[0])).abs() + (y - i64::from(body[1])).abs() == 1);
    if runtime.settlement_started
        || runtime.player_dead
        || target.is_none()
        || !cleared(runtime)?
        || !adjacent
    {
        return publish(runtime, packet(1, 45, vec![0, 20, 0]));
    }
    let (mut destination, index) = target.ok_or_else(invalid)?;
    let run = runtime.wisdom.as_ref().ok_or_else(invalid)?;
    if destination == 100000222 && super::room(run.boss_map)?.is_some() {
        destination = run.boss_map;
    }
    let kind = run.reward_plan.as_ref().map_or(0, |p| p.native_type);
    runtime.map_id = destination;
    runtime.room = index;
    let body29 = filtered(destination, kind, runtime.killed_by_map.get(&destination))?;
    runtime.room_kills.clear();
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    publish(runtime, packet(1, 45, vec![1]))?;
    if let Some(plan) = initialization(runtime, runtime.wisdom.as_ref().ok_or_else(invalid)?)? {
        publish(runtime, plan.packet)?;
        runtime.wisdom = Some(plan.after_send);
    }
    let body29 = crate::ordinary3_room::visit(runtime, body29);
    publish(runtime, packet(0, 29, body29))?;
    if loopback {
        runtime.room_load = true;
    }
    let fatigue =
        crate::entry_selection::ordinary_selection_bodies(row.ok_or_else(invalid)?, now, true)?
            .fatigue36
            .to_vec();
    publish(runtime, packet(0, 36, fatigue))
}
