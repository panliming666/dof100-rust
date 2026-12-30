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

/// The fixed fd72 HoneyTime rejection is supported only for a real current
/// ordinary town owner under the already closed default configuration.
/// It does not call any activity ledger, clock, or reward service.
pub(crate) const HONEY_TIME_CLOSED_ACK: [u8; 7] = [0, 19, 0, 57, 1, 0, 0];
pub(crate) const HONEY_TIME_CLOSED_TEXT: &str = "累积在线得好礼未开启或奖励资料不完整。";

pub(crate) fn is_honey_time_request(opcode: u16, body: &[u8]) -> bool {
    opcode == 680 && event_id(body) == 313
}

/// Some(true) means the exact failure ACK is followed by the original two
/// private feedback notices. Some(false) is the refresh-only failure ACK.
/// All other activity/owner/configuration cases remain with existing routes.
pub(crate) fn closed_honey_time_reply(
    opcode: u16,
    body: &[u8],
    current_owner: bool,
    phase: &str,
    master_closed: bool,
) -> Option<bool> {
    if !is_honey_time_request(opcode, body) || !current_owner || phase != "Town" || !master_closed {
        return None;
    }
    // HandleHoneyAsync only considers group zero a refresh if the body
    // is exactly eight bytes. Closed non-refresh requests add feedback
    // but do not interpret a slot or establish eligibility.
    let read = body.len() == 8 && body[4..8] == [0; 4];
    Some(!read)
}

/// Fixed fd72 MakeSummerDrink03Async master-off refusal. The source
/// recognizes event 322 from four bytes even if the recipe is malformed;
/// master-off means rejection before any fruit exchange.
pub(crate) const SUMMER_JUICE_CLOSED_ACK: [u8; 7] = [0, 19, 0, 66, 1, 0, 0];
pub(crate) const SUMMER_JUICE_CLOSED_TEXT: &str = "消暑果汁机 · 未扣水果，活动未开启。";

pub(crate) fn is_summer_juice_request(opcode: u16, body: &[u8]) -> bool {
    opcode == 680 && event_id(body) == 322
}

pub(crate) fn closed_summer_juice_reply(
    opcode: u16,
    body: &[u8],
    current_owner: bool,
    phase: &str,
    master_closed: bool,
) -> bool {
    is_summer_juice_request(opcode, body) && current_owner && phase == "Town" && master_closed
}

#[cfg(test)]
mod closed_summer_juice_tests {
    use super::*;

    #[test]
    fn master_off_refuses_recognized_valid_or_malformed_recipe_without_exchange() {
        let mut body = 322_u32.to_le_bytes().to_vec();
        body.extend(111_i32.to_le_bytes());
        body.extend(1_i32.to_le_bytes());
        body.extend(0_i32.to_le_bytes());
        for len in 4..=16 {
            assert!(closed_summer_juice_reply(
                680,
                &body[..len],
                true,
                "Town",
                true
            ));
        }
        body.extend([0; 4]);
        assert!(closed_summer_juice_reply(680, &body, true, "Town", true));
        assert_eq!(SUMMER_JUICE_CLOSED_ACK, [0, 19, 0, 66, 1, 0, 0]);
        assert_eq!(
            SUMMER_JUICE_CLOSED_TEXT,
            "消暑果汁机 · 未扣水果，活动未开启。"
        );
    }

    #[test]
    fn no_other_event_owner_phase_or_configuration_changes() {
        let body = 322_u32.to_le_bytes();
        for (owner, phase, closed) in [
            (false, "Town", true),
            (true, "Roster", true),
            (true, "Dungeon", true),
            (true, "DungeonSelect", true),
            (true, "Town", false),
        ] {
            assert!(!closed_summer_juice_reply(680, &body, owner, phase, closed));
        }
        assert!(!closed_summer_juice_reply(681, &body, true, "Town", true));
        assert!(!closed_summer_juice_reply(
            680,
            &body[..3],
            true,
            "Town",
            true
        ));
        assert!(!closed_summer_juice_reply(
            680,
            &313_u32.to_le_bytes(),
            true,
            "Town",
            true
        ));
        let existing = unhandled_activity(680, &body, false).unwrap();
        assert_eq!(existing.body, SUMMER_JUICE_CLOSED_ACK);
        assert!(unhandled_activity(680, &body, true).is_none());
    }
}

#[cfg(test)]
mod closed_honey_time_tests {
    use super::*;

    #[test]
    fn fixed_closed_refresh_and_nonrefresh_share_only_failure_ack() {
        let mut refresh = 313_u32.to_le_bytes().to_vec();
        refresh.extend(0_i32.to_le_bytes());
        assert_eq!(
            closed_honey_time_reply(680, &refresh, true, "Town", true),
            Some(false)
        );
        assert_eq!(HONEY_TIME_CLOSED_ACK, [0, 19, 0, 57, 1, 0, 0]);
        assert!(!HONEY_TIME_CLOSED_TEXT.is_empty());

        for group in [-1_i32, 0, 1, 2, 3] {
            let mut nonrefresh = 313_u32.to_le_bytes().to_vec();
            nonrefresh.extend(group.to_le_bytes());
            nonrefresh.extend(0_i32.to_le_bytes());
            assert_eq!(
                closed_honey_time_reply(680, &nonrefresh, true, "Town", true),
                Some(true)
            );
        }
        // Source rejects even an incomplete non-refresh body for this event.
        assert_eq!(
            closed_honey_time_reply(680, &refresh[..4], true, "Town", true),
            Some(true)
        );
        assert_eq!(
            closed_honey_time_reply(680, &refresh[..7], true, "Town", true),
            Some(true)
        );
    }

    #[test]
    fn no_new_owner_phase_or_activity_activation() {
        let mut refresh = 313_u32.to_le_bytes().to_vec();
        refresh.extend(0_i32.to_le_bytes());
        for (owner, phase, closed) in [
            (false, "Town", true),
            (true, "Roster", true),
            (true, "Dungeon", true),
            (true, "DungeonSelect", true),
            (true, "Town", false),
        ] {
            assert_eq!(
                closed_honey_time_reply(680, &refresh, owner, phase, closed),
                None
            );
        }
        assert_eq!(
            closed_honey_time_reply(681, &refresh, true, "Town", true),
            None
        );
        assert_eq!(
            closed_honey_time_reply(680, &refresh[..3], true, "Town", true),
            None
        );
        assert_eq!(
            closed_honey_time_reply(680, &312_u32.to_le_bytes(), true, "Town", true),
            None
        );
        // Existing preselection fallback remains unchanged.
        let fallback = unhandled_activity(680, &refresh, false).unwrap();
        assert_eq!(fallback.class, 1);
        assert_eq!(fallback.opcode, 680);
        assert_eq!(fallback.body, HONEY_TIME_CLOSED_ACK);
        assert!(unhandled_activity(680, &refresh, true).is_none());
    }
}
