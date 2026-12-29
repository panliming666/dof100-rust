//! c1 full switch snapshots. Legacy 68d38 encoders retain their original pin.
use crate::{
    skill_switch_projection::{self, SwitchLoadout},
    store::StoreError,
    town_entry::EntryPacket,
};

/// Full N1361 always lists all 38 targets, including absent references.
pub fn full_switch_body(view: &SwitchLoadout, clear_skill: bool) -> Vec<u8> {
    let mut body = (if clear_skill { 0u16 } else { view.skill }).to_le_bytes().to_vec();
    body.push(38);
    for target in 0..38u8 {
        let part = view.parts.iter().find(|part| part.target == target);
        body.extend([u8::from(part.is_some()), target, part.map_or(49, |part| part.list)]);
        body.extend(part.map_or(u16::MAX, |part| part.slot).to_le_bytes());
    }
    body
}

fn full_packet(view: &SwitchLoadout, clear_skill: bool) -> EntryPacket {
    EntryPacket { class: 0, opcode: 1361, body: full_switch_body(view, clear_skill), compressed: false }
}

/// SendSwitchInventoryAsync clears a nonzero skill before replaying it.
/// Use at the actual C4/C1421/readiness boundary, not as a replacement delta.
pub fn inventory_packets(view: &SwitchLoadout) -> Vec<EntryPacket> {
    let mut packets = Vec::new();
    if view.skill != 0 { packets.push(full_packet(view, true)); }
    packets.push(full_packet(view, false));
    packets
}

/// SyncSwitchChangesAsync retains the old N1360 delta for the same skill.
/// A skill change uses the entire clear/replay sequence, including skill zero.
pub fn change_packets(previous: &SwitchLoadout, current: &SwitchLoadout) -> Result<Vec<EntryPacket>, StoreError> {
    if previous.skill != current.skill { return Ok(inventory_packets(current)); }
    Ok(skill_switch_projection::change_packet(previous, current)?.into_iter().map(|(opcode, body)| EntryPacket {
        class: 0, opcode, body, compressed: false,
    }).collect())
}
