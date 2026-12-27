//! Native player death and self-revival in the ordinary single-player tutorial.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
};

pub struct TutorialLifePlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
}
fn known(runtime: &RoomRuntime) -> Result<(), StoreError> {
    NativeTutorialCatalog::pinned()?;
    if NativeTutorialCatalog::metadata()?["Routes"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .any(|route| route["Dungeon"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        Ok(())
    } else {
        Err(StoreError::InvalidRecord)
    }
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn life(row: &CharacterRecord, dead: bool) -> EntryPacket {
    let mut body = row.id.to_le_bytes().to_vec();
    body.extend([u8::from(!dead), 0]);
    packet(0, 32, body)
}

/// C40 payload contents are ignored. The source repeats the life notification
/// for a repeated six-byte report and clears every existing potion cooldown.
pub fn plan40(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
) -> Result<TutorialLifePlan, StoreError> {
    let mut plan = TutorialLifePlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        plan.packets.push(packet(1, 40, vec![0, 20, 0]));
        return Ok(plan);
    }
    known(runtime)?;
    if runtime.phase == "Dungeon" && !runtime.settlement_started && body.len() == 6 {
        plan.runtime.player_dead = true;
        plan.runtime.potion_ready_at.clear();
        plan.packets.push(life(row, true));
    }
    Ok(plan)
}
