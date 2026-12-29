//! Generic Wisdom C37 without manufacturing an ordinary/tutorial completion.
use super::{DUNGEON, invalid};
use crate::{
    room_loading::{self, RoomLoadingContext, RoomRuntime},
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};

/// Wisdom is elite group zero. Its first load has no deployment save. The
/// retained logical Selected is read directly, including a stale fixed pool.
pub fn execute(
    runtime: &mut RoomRuntime,
    row: Option<&CharacterRecord>,
    context: &RoomLoadingContext,
    growth_contract: bool,
    mut publish: impl FnMut(&RoomRuntime, EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    if runtime.dungeon_id != DUNGEON {
        return Err(invalid());
    }
    let mut plan = room_loading::plan_loading_with_switch(row, runtime, context, growth_contract)?;
    if !plan.accepted {
        for packet in plan.packets {
            publish(runtime, packet)?;
        }
        return Ok(());
    }
    // Phase/LoadedRooms/PendingRoom are changed before ACK37. The timing
    // object and both buff caches remain until their respective writes pass.
    plan.runtime.room_load = runtime.room_load;
    plan.runtime.pc_room_buff = runtime.pc_room_buff;
    plan.runtime.privilege_buff_entry = runtime.privilege_buff_entry;
    *runtime = plan.runtime;
    for packet in plan.packets {
        let opcode = packet.opcode;
        let buff = if matches!(opcode, 473 | 474) && packet.body.len() >= 5 {
            Some(u32::from_le_bytes(
                packet.body[1..5].try_into().expect("buff bytes"),
            ))
        } else {
            None
        };
        for projected in crate::skill_switch_c1::upgrade_legacy_packet(packet)? {
            publish(runtime, projected)?;
        }
        if opcode == 30 {
            runtime.room_load = false;
        }
        match (opcode, buff) {
            (473, Some(1249 | 1250)) => runtime.pc_room_buff = buff.expect("matched buff"),
            (474, Some(1249 | 1250)) => runtime.pc_room_buff = 0,
            (473, Some(1298)) => runtime.privilege_buff_entry = runtime.dungeon_entered_at_ticks,
            (474, Some(1298)) => runtime.privilege_buff_entry = 0,
            _ => {}
        }
    }
    if let Some(packet) = room_loading::preserved_life(row.ok_or_else(invalid)?, runtime) {
        publish(runtime, packet)?;
    }
    Ok(())
}
