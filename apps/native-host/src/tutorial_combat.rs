//! Native tutorial completion and C39 combat plans. Every caller commits the
//! returned character before publishing packets or replacing its room state.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
};
use serde_json::{Value, json};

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
pub struct TutorialRoomCompletion {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub completed: bool,
}

/// Exact CompleteNativeTutorialRoomAsync predicate. This source hook itself
/// has no phase/owner check; C37 and C39 establish their own command boundary.
/// In particular, defeating every boss is sufficient while normal enemies
/// remain. Dungeon 7115 uses its separate final-room C39 notification.
pub fn complete_native_room(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
) -> Result<TutorialRoomCompletion, StoreError> {
    let mut result = TutorialRoomCompletion {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
        completed: false,
    };
    if runtime.dungeon_id == 7115 || runtime.op31_sent {
        return Ok(result);
    }
    let catalog = NativeTutorialCatalog::metadata()?;
    let layouts = catalog["Layouts"].as_array().ok_or_else(invalid)?;
    if !layouts
        .iter()
        .any(|layout| layout["Id"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        return Ok(result);
    }
    let boss = layouts.iter().any(|layout| {
        layout["Rooms"].as_array().is_some_and(|rooms| {
            rooms.iter().any(|room| {
                room["Id"].as_u64() == Some(u64::from(runtime.map_id))
                    && room["X"] == layout["BossX"]
                    && room["Y"] == layout["BossY"]
            })
        })
    });
    if !boss {
        return Ok(result);
    }
    let Some(room) = catalog["Rooms"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|room| room["Id"].as_u64() == Some(u64::from(runtime.map_id)))
    else {
        return Ok(result);
    };
    let enemies = room["Enemies"].as_array().ok_or_else(invalid)?;
    let all_enemies = enemies.iter().all(|actor| {
        actor
            .as_u64()
            .and_then(|actor| u32::try_from(actor).ok())
            .is_some_and(|actor| runtime.room_kills.contains(&actor))
    });
    let bosses = room["Monsters"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter_map(|monster| {
            let cells = monster.as_array().filter(|cells| cells.len() > 3)?;
            matches!(cells[3].as_i64(), Some(3 | 8))
                .then(|| {
                    cells[0]
                        .as_u64()
                        .and_then(|actor| u32::try_from(actor).ok())
                })
                .flatten()
        })
        .collect::<Vec<_>>();
    let all_bosses = !bosses.is_empty()
        && bosses
            .iter()
            .all(|actor| runtime.room_kills.contains(actor));
    if !all_enemies && !all_bosses {
        return Ok(result);
    }
    result.runtime.op31_sent = true;
    result.runtime.settlement_started = true;
    let mut state = row.state()?;
    if state.get("tutorial_finished").and_then(Value::as_bool) != Some(true) {
        state["tutorial_finished"] = json!(true);
        result.character.state_json = state.to_string();
    }
    result.packets.push(packet(0, 31, vec![0]));
    result.completed = true;
    Ok(result)
}
