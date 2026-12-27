//! Ordinary tutorial C46. This command records the native tutorial marker;
//! tutorial routes do not publish the ordinary settlement/card protocol.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
    tutorial_combat::complete_native_room,
};
use serde_json::json;

pub struct TutorialFinishPlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
}

/// Original BOSS_DIE_CHECK publishes N115, then uses a nonzero reported
/// actor to update tutorial RoomKills. It does not award a C39 kill.
pub fn plan117(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
) -> Result<TutorialFinishPlan, StoreError> {
    let mut plan = TutorialFinishPlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        plan.packets.push(EntryPacket {
            class: 1,
            opcode: 117,
            body: vec![0, 20, 0],
            compressed: false,
        });
        return Ok(plan);
    }
    NativeTutorialCatalog::pinned()?;
    if !NativeTutorialCatalog::metadata()?["Routes"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .any(|route| route["Dungeon"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        return Err(StoreError::InvalidRecord);
    }
    let actor = body
        .get(2..4)
        .map_or(0, |bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    plan.packets.push(EntryPacket {
        class: 0,
        opcode: 115,
        body: vec![1, 1, actor as u8, (actor >> 8) as u8],
        compressed: false,
    });
    if runtime.dungeon_id != 7115 && actor != 0 {
        plan.runtime.room_kills.insert(u32::from(actor));
        let completed = complete_native_room(row, &plan.runtime)?;
        plan.character = completed.character;
        plan.runtime = completed.runtime;
        plan.packets.extend(completed.packets);
    }
    Ok(plan)
}

/// The original dispatcher ignores C46 body and phase for tutorial routes.
/// A selected stale owner is rejected by its shared command guard first.
pub fn plan46(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<TutorialFinishPlan, StoreError> {
    let mut plan = TutorialFinishPlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        plan.packets.push(EntryPacket {
            class: 1,
            opcode: 46,
            body: vec![0, 20, 0],
            compressed: false,
        });
        return Ok(plan);
    }
    NativeTutorialCatalog::pinned()?;
    if !NativeTutorialCatalog::metadata()?["Routes"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .any(|route| route["Dungeon"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        return Err(StoreError::InvalidRecord);
    }
    if runtime.dungeon_id != 7115 && !runtime.op31_sent {
        return Ok(plan);
    }
    let mut state = row.state()?;
    if state
        .get("tutorial_finished")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        state["tutorial_finished"] = json!(true);
        plan.character.state_json = state.to_string();
    }
    Ok(plan)
}
