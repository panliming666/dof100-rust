//! Original fallback branches for activity requests. These are deliberately
//! not a universal substitute for recognized, unfinished activity handlers.
//! Source: GameServer.cs 2592..2648, FestivalRoutes.cs, WorldTreeDisplay.cs,
//! FlowerAttendance.cs, PandaMatch.cs and BrokenJar.cs (68d38fbd).
use crate::town_entry::EntryPacket;

fn event_id(body: &[u8]) -> u32 {
    body.get(..4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().expect("checked size")))
        .unwrap_or(0)
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode,
        body,
        compressed: false,
    }
}

/// Return only the terminal rejection reached by the original dispatcher.
/// None means there is no fallback for this request: recognized activity
/// operations must be dispatched to their actual implementations instead.
/// The host's generic stale-selected ownership gate runs before this helper.
pub fn unhandled_activity(opcode: u16, body: &[u8], current_player: bool) -> Option<EntryPacket> {
    let id = event_id(body);
    match opcode {
        680 => {
            // These Source routes run before CurrentPlayer, including growth
            // selection, which must not be classified as an unknown activity.
            if matches!(id, 312 | 389 | 615 | 320 | 368 | 851 | 2107)
                || (current_player && matches!(id, 313 | 322 | 601 | 2557))
            {
                return None;
            }
            let mut reply = vec![0, 19, 0];
            reply.extend(id.to_le_bytes());
            Some(packet(opcode, reply))
        }
        681 => {
            if matches!(id, 368 | 851 | 2107)
                || (current_player
                    && matches!(
                        id,
                        312 | 389 | 4171 | 4182 | 601 | 2557 | 4179 | 2370 | 2208 | 2637
                    ))
            {
                return None;
            }
            // Source ReplyActivity03Async allocates its full 47-byte rejected
            // form. It echoes aligned requests of 8 through 44 bytes only.
            let mut reply = vec![0; 47];
            reply[1..3].copy_from_slice(&19u16.to_le_bytes());
            reply[3..7].copy_from_slice(&id.to_le_bytes());
            if (8..=44).contains(&body.len()) && body.len().is_multiple_of(4) {
                reply[7..7 + body.len() - 4].copy_from_slice(&body[4..]);
            }
            Some(packet(opcode, reply))
        }
        // The legacy C613 is never a claim handler. C614 is recognized for
        // a selected owner; it must keep its proper Jar progression route.
        613 => Some(packet(opcode, vec![0, 1, 0])),
        614 if !current_player => Some(packet(opcode, vec![0, 1, 0])),
        _ => None,
    }
}
