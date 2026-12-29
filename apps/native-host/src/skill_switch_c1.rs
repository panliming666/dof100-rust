//! c1 full switch snapshots. Legacy 68d38 encoders retain their original pin.
use crate::{
    skill_switch_projection::{self, SwitchLoadout},
    store::StoreError,
    town_entry::EntryPacket,
};

/// Full N1361 always lists all 38 targets, including absent references.
pub fn full_switch_body(view: &SwitchLoadout, clear_skill: bool) -> Vec<u8> {
    full_body(if clear_skill { 0u16 } else { view.skill }, |target| {
        view.parts
            .iter()
            .find(|part| part.target == target)
            .map(|part| (part.list, part.slot))
    })
}

fn full_body(skill: u16, reference: impl Fn(u8) -> Option<(u8, u16)>) -> Vec<u8> {
    let mut body = skill.to_le_bytes().to_vec();
    body.push(38);
    for target in 0..38u8 {
        let part = reference(target);
        body.extend([
            u8::from(part.is_some()),
            target,
            part.map_or(49, |part| part.0),
        ]);
        body.extend(part.map_or(u16::MAX, |part| part.1).to_le_bytes());
    }
    body
}

/// Opt-in c1 send-boundary projection for existing legacy full snapshots.
/// This reads only already computed wire references, never store/actor state.
/// The caller explicitly identifies a legacy producer, even when its bytes
/// happen to equal a c1 full snapshot (for example a dense 38-part list).
pub fn upgrade_legacy_packet(packet: EntryPacket) -> Result<Vec<EntryPacket>, StoreError> {
    if packet.class != 0 || packet.opcode != 1361 {
        return Ok(vec![packet]);
    }
    let body = &packet.body;
    if packet.compressed || body.len() < 3 || body.len() != 3 + usize::from(body[2]) * 5 {
        return Err(StoreError::InvalidRecord);
    }
    let selectors = body[3..].chunks_exact(5).collect::<Vec<_>>();
    if selectors.iter().any(|part| part[0] != 1) {
        return Err(StoreError::InvalidRecord);
    }
    let skill = u16::from_le_bytes([body[0], body[1]]);
    let reference = |target| {
        selectors
            .iter()
            .find(|part| part[1] == target)
            .map(|part| (part[2], u16::from_le_bytes([part[3], part[4]])))
    };
    let mut bodies = Vec::new();
    if skill != 0 {
        bodies.push(full_body(0, reference));
    }
    bodies.push(full_body(skill, reference));
    Ok(bodies
        .into_iter()
        .map(|body| EntryPacket {
            class: 0,
            opcode: 1361,
            body,
            compressed: false,
        })
        .collect())
}

/// The caller explicitly identifies an already projected c1 producer. The
/// format check validates that promise; it does not infer producer identity.
pub fn projected_packet(packet: EntryPacket) -> Result<EntryPacket, StoreError> {
    if packet.class == 0 && packet.opcode == 1361 {
        let body = &packet.body;
        if packet.compressed
            || body.len() != 193
            || body[2] != 38
            || !body[3..]
                .chunks_exact(5)
                .enumerate()
                .all(|(target, part)| part[0] <= 1 && usize::from(part[1]) == target)
        {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(packet)
}

fn full_packet(view: &SwitchLoadout, clear_skill: bool) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode: 1361,
        body: full_switch_body(view, clear_skill),
        compressed: false,
    }
}

/// SendSwitchInventoryAsync clears a nonzero skill before replaying it.
/// Use at the actual C4/C1421/readiness boundary, not as a replacement delta.
pub fn inventory_packets(view: &SwitchLoadout) -> Vec<EntryPacket> {
    let mut packets = Vec::new();
    if view.skill != 0 {
        packets.push(full_packet(view, true));
    }
    packets.push(full_packet(view, false));
    packets
}

/// SyncSwitchChangesAsync retains the old N1360 delta for the same skill.
/// A skill change uses the entire clear/replay sequence, including skill zero.
pub fn change_packets(
    previous: &SwitchLoadout,
    current: &SwitchLoadout,
) -> Result<Vec<EntryPacket>, StoreError> {
    if previous.skill != current.skill {
        return Ok(inventory_packets(current));
    }
    Ok(skill_switch_projection::change_packet(previous, current)?
        .into_iter()
        .map(|(opcode, body)| EntryPacket {
            class: 0,
            opcode,
            body,
            compressed: false,
        })
        .collect())
}
