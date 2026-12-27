//! Ordinary tutorial C46. This command records the native tutorial marker;
//! tutorial routes do not publish the ordinary settlement/card protocol.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
};
use serde_json::json;

pub struct TutorialFinishPlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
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
