//! Detached F189 private current-owner no-team/no-run refusal bridge.
//! No registration. Future exact class1 C1833/4/5 caller must already hold
//! the existing serialized native command gate. No public map, adventure
//! action, team creation, run/settlement, RNG, reward or asset path added.
use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    arad_conquest_no_run_refusal,
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::arad_conquest_no_run_refusal::ConquestOwnerRead,
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};
#[path = "game_arad_conquest_no_run_refusal/gabriel.rs"]
mod gabriel;

/// Same exact current-owner guard as actual F189; closed default source
/// refusal only. No shop opening, purchase or generic action permission.
pub(super) fn try_gabriel_closed_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    op: u16,
    body: &[u8],
) -> io::Result<bool> {
    gabriel::try_closed_refusal(writer, session, services, op, body)
}

const CONFIG_LIMIT: u64 = 1_048_576;

#[derive(Clone, PartialEq, Eq)]
struct Profile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
}
fn profile(services: &Services) -> Option<Profile> {
    // Narrow actual fixture: operator master true and all events disabled.
    // The original Arad refusal is not an activity, this is only a scope
    // fence preventing unrelated active profiles from being observed here.
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected {
        return None;
    }
    let file = File::open(services.activity_file.as_ref()?).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > CONFIG_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let raw = ActivitySnapshot::parse(&text).ok()?;
    if !raw.master_enabled
        || raw.events.iter().any(|event| event.enabled)
        || !raw
            .events
            .iter()
            .any(|event| event.id == 2403 && !event.enabled)
        || raw.revision != live.schedule.revision
        || crate::journey_schedule::JourneySchedule::from_shared_json(&text).ok()? != live.schedule
        || services.journey_schedule.refresh().ok()? != live
    {
        return None;
    }
    Some(Profile { raw, live })
}
fn now(services: &Services) -> Option<i64> {
    i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()
}
#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}
fn identity(session: &Session, services: &Services) -> Option<Identity> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || session.entry_quest_pending
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || !room.backpack_init_sent
        || room.channel_entry_area_pending
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.pending_story_walk.is_some()
        || room.active_dungeon_route.is_some()
        || room.wisdom.is_some()
        || room.settlement_started
        || room.settlement_published
        || session.scene_guild != 0
        || session.scene_circle != 0
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 9
        || row.state().ok()?.get("grow_type")?.as_u64() != Some(0)
        || cached.account.id != row.account_id
        || cached.characters.len() != 1
        || !super::story3147_current_town_owner(session, services).ok()?
    {
        return None;
    }
    let physical = &cached.characters[0];
    if physical.id != row.id
        || physical.account_id != row.account_id
        || (physical != row
            && crate::selection_switch::source_selected_runtime(cached, physical)
                .ok()
                .as_ref()
                != Some(row))
    {
        return None;
    }
    let binding = super::sole_ordinary_hero_owner(session, services, Some(cached))?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let day = crate::journey::service_day(now(services)?).ok()?;
    let adventure = session.endpoint.adventure().ok()??;
    if day <= 0
        || adventure.owner != row.id
        || adventure.day != day
        || adventure.challenge_award_pending
        || adventure.progress.coins != 0
        || adventure.progress.materials.get("Ticket")?.as_i64() != Some(10)
    {
        return None;
    }
    // The observed genuine retained introduction and exact same-day no-run
    // state are checked against the current fresh row, not just this cache.
    Some(Identity { binding, day })
}
fn still_current(
    session: &Session,
    services: &Services,
    initial: &Profile,
    expected: &Identity,
) -> bool {
    identity(session, services).as_ref() == Some(expected)
        && profile(services).as_ref() == Some(initial)
}
fn fresh_owner(
    session: &Session,
    services: &Services,
    expected: &Identity,
) -> Option<ConquestOwnerRead> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    // Prevent optional reads on non-singleton selected shapes. The
    // dedicated read never propagates RevisionConflict into ordinary C4.
    if cached.characters.len() != 1 {
        return None;
    }
    let fresh = services
        .store
        .conquest_no_run_owner_read(&row.account_id, row.id)
        .ok()?;
    if fresh.account_id != expected.binding.account
        || fresh.row.id != expected.binding.character
        || fresh.revision != cached.revision
        || cached.account.id != fresh.account_id
        || cached.characters.as_slice() != std::slice::from_ref(&fresh.row)
        || (fresh.row != *row
            && crate::selection_switch::source_selected_runtime(cached, &fresh.row)
                .ok()
                .as_ref()
                != Some(row))
        || cached
            .globals
            .get("AdventureAccounts")?
            .get(&fresh.account_id)
            != Some(&fresh.adventure)
    {
        return None;
    }
    Some(fresh)
}

/// Called only under the established serialized command gate. The sole
/// emitted packet is the exact source Fail1. No C1395 refresh, no account
/// normalization/advance/RNG, no state or cache adopted, no shared output.
pub(super) fn try_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    op: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !arad_conquest_no_run_refusal::exact_request(op, body) {
        return Ok(false);
    }
    let Some(initial) = profile(services) else {
        return Ok(false);
    };
    let Some(expected) = identity(session, services) else {
        return Ok(false);
    };
    let Some(saved) = fresh_owner(session, services, &expected) else {
        return Ok(false);
    };
    if !still_current(session, services, &initial, &expected) {
        return Ok(false);
    }
    let Some(at) = now(services) else {
        return Ok(false);
    };
    let Some(packet) = arad_conquest_no_run_refusal::plan_exact_refusal(
        &saved.row,
        &saved.adventure,
        &session.room_runtime,
        op,
        body,
        at,
    ) else {
        return Ok(false);
    };
    let Some(fresh) = fresh_owner(session, services, &expected) else {
        return Ok(false);
    };
    if fresh != saved || !still_current(session, services, &initial, &expected) {
        return Ok(false);
    }
    let Some(at) = now(services) else {
        return Ok(false);
    };
    // Guard the separate source campaign and account service day again
    // after the two potentially blocking read-only snapshots.
    if !arad_conquest_no_run_refusal::own_empty_conquest(&fresh.row, &fresh.adventure, at) {
        return Ok(false);
    }
    writer.write_packet(
        MessageKey {
            class: packet.class,
            opcode: packet.opcode,
        },
        &packet.body,
        packet.compressed,
    )?;
    Ok(true)
}
