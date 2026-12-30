//! Source #509 exact sole-founder ordinary hall visit. No generic Town8
//! catalog, private peer admission, shop, promotion or persistent location.
use super::*;
use crate::online_delivery::OwnerBinding;

const STREET: [u8; 10] = [38, 0, 0, 0, 0, 110, 2, 196, 0, 5];
const HALL: [u8; 10] = [8, 0, 0, 0, 0, 244, 1, 200, 0, 5];

pub(super) enum Trip {
    Prechecked(OwnerBinding),
    Inside {
        binding: OwnerBinding,
        returning: bool,
    },
}
fn target(body: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(..4)?.try_into().ok()?))
}
fn live_at(session: &Session, position: &[u8; 10]) -> bool {
    let room = &session.room_runtime;
    room.phase == "Town"
        && target(position) == Some(room.town)
        && u32::from(position[4]) == room.area
        && i32::from(u16::from_le_bytes([position[5], position[6]])) == room.x
        && i32::from(u16::from_le_bytes([position[7], position[8]])) == room.y
        && position[9] == room.dir
}
fn ready(session: &Session) -> bool {
    let room = &session.room_runtime;
    room.phase == "Town"
        && room.backpack_init_sent
        && !session.entry_quest_pending
        && !room.channel_entry_area_pending
        && !room.in_login_room
        && room.active_dungeon_route.is_none()
        && room.pending_story_walk.is_none()
        && room.dungeon_id == 0
        && !room.player_dead
}
fn binding(session: &Session, services: &Services) -> io::Result<Option<OwnerBinding>> {
    if !ready(session) || !story3147_current_town_owner(session, services)? {
        return Ok(None);
    }
    session.endpoint.binding().map_err(db)
}
fn solitary(services: &Services, binding: &OwnerBinding) -> io::Result<bool> {
    Ok(services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town view lock"))?
        .current_party(binding)
        .is_none())
}
fn founder(session: &Session, services: &Services, now: u64) -> io::Result<bool> {
    let Some(binding) = binding(session, services)? else {
        return Ok(false);
    };
    if !solitary(services, &binding)? {
        return Ok(false);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let snapshot = services
        .store
        .account_snapshot(&binding.account)
        .map_err(db)?;
    let scope = crate::guild::facility::Scope {
        expected: &snapshot,
        row,
        account: &binding.account,
        current_owner: true,
        phase: "Town",
        now: (now / 1000) as i64,
    };
    crate::guild::facility::first_hall_owner(&services.store, &scope).map_err(db)
}
fn exact_precheck(body: &[u8], position: &[u8; 10]) -> bool {
    body.len() == 17
        && &body[..10] == position
        && body[10..16].iter().all(|&b| b == 0)
        && body[16] == 3
}
fn is_inside(session: &Session) -> bool {
    session.room_runtime.town == 8 && session.room_runtime.area == 0
}
fn denied_area(writer: &mut SharedWriter, body: &[u8]) -> io::Result<()> {
    let mut reply = vec![0, 20, 0];
    reply.extend(body.get(..5).unwrap_or(&[0; 5]));
    send(writer, 1, 36, &reply)
}

pub(super) fn precheck(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    if !is_inside(session) && target(body) != Some(8) {
        if matches!(session.guild_hall_trip, Some(Trip::Prechecked(_))) {
            session.guild_hall_trip = None;
        }
        return Ok(false);
    }
    let own = binding(session, services)?;
    if is_inside(session) {
        let valid = matches!((&session.guild_hall_trip,own), (Some(Trip::Inside{binding,..}),Some(current)) if *binding==current)
            && live_at(session, &HALL)
            && exact_precheck(body, &STREET);
        if let Some(Trip::Inside { returning, .. }) = session.guild_hall_trip.as_mut() {
            *returning = valid;
        }
        send(writer, 1, 745, if valid { &[1] } else { &[0, 19, 0] })?;
    } else {
        // Source #509 prior is the actual normal C1418 default Seria exit.
        // The native volatile door witness is produced only by existing
        // legitimate source-aligned room exit, not by request coordinates.
        let valid = exact_precheck(body, &HALL)
            && live_at(session, &STREET)
            && session.room_runtime.seria_door_sent_until > services.clock.monotonic_millis()?
            && own.is_some()
            && founder(session, services, now)?;
        session.guild_hall_trip = if valid {
            own.map(Trip::Prechecked)
        } else {
            None
        };
        send(writer, 1, 745, if valid { &[1] } else { &[0, 19, 0] })?;
    }
    Ok(true)
}
fn move_without_save(
    writer: &mut SharedWriter,
    session: &mut Session,
    position: &[u8; 10],
) -> io::Result<()> {
    let room = &mut session.room_runtime;
    room.town = target(position).expect("fixed hall route");
    room.area = u32::from(position[4]);
    room.x = i32::from(u16::from_le_bytes([position[5], position[6]]));
    room.y = i32::from(u16::from_le_bytes([position[7], position[8]]));
    room.dir = position[9];
    room.seria_motion = None;
    room.pending_story_walk = None;
    room.seria_entry_town = 0;
    room.seria_door_sent_until = 0;
    room.in_login_room = false;
    // Original Town8 is not a RememberTown public region; the return is
    // the exact previously observed ordinary street. Never write a guild,
    // position or quest/pass fact. Existing C132 packet builder preserves
    // source N23 -> N24 and same current selected actor.
    crate::town_movement::resend_area(session.selected.as_ref(), room, true, |p| {
        writer.write_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            &p.body,
            p.compressed,
        )
    })
}
pub(super) fn movement(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    let inside = is_inside(session);
    if !inside && !(opcode == 36 && target(body) == Some(8)) {
        if matches!(session.guild_hall_trip, Some(Trip::Prechecked(_))) {
            session.guild_hall_trip = None;
        }
        return Ok(false);
    }
    if opcode != 36 {
        // Only the fixed source hall trip is enabled, not other Hall scene
        // movement, dungeon selection or generic movement eligibility.
        if opcode == 15 {
            send(writer, 1, 15, &[0, 20, 0])?;
        }
        return Ok(true);
    }
    let own = binding(session, services)?;
    let trip = session.guild_hall_trip.take();
    if inside {
        let valid = matches!((&trip,own), (Some(Trip::Inside{binding,returning:true}),Some(current)) if *binding==current)
            && live_at(session, &HALL)
            && body == STREET;
        if valid {
            move_without_save(writer, session, &STREET)?;
        } else {
            session.guild_hall_trip = trip;
            denied_area(writer, body)?;
        }
    } else {
        let valid = matches!((&trip,&own),(Some(Trip::Prechecked(old)),Some(current)) if old==current)
            && live_at(session, &STREET)
            && body == HALL
            && session.room_runtime.seria_door_sent_until > services.clock.monotonic_millis()?
            && founder(session, services, now)?;
        if valid {
            session.guild_hall_trip = own.map(|binding| Trip::Inside {
                binding,
                returning: false,
            });
            move_without_save(writer, session, &HALL)?;
        } else {
            denied_area(writer, body)?;
        }
    }
    Ok(true)
}
