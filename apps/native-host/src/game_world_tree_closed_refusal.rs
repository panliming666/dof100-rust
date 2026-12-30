//! Current own A126 closed first-Tree refusal only. Actual closed-ready
//! marker and two fresh indexed reads; no state write, active claim,
//! general activity authority, new N2163 or other packet publication.
use super::super::{Services, Session};
use super::{OwnerDay, State as LoginState, day_week, trusted_seconds};
use crate::{
    online_delivery::SharedWriter,
    store::CharacterRecord,
    world_tree_closed_refusal::{ClosedProfile, Context, exact_request, plan_closed},
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};

const CONFIG_LIMIT: u64 = 1_048_576;

fn capture_closed(services: &Services) -> Option<ClosedProfile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected
        || !live.schedule.world_tree_isolated_closed
        || live.schedule.world_tree_isolated_active
    {
        return None;
    }
    let file = File::open(services.activity_file.as_ref()?).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut raw = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut raw).ok()?;
    if raw.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let profile = ClosedProfile::checked(&raw, &live)?;
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Some(profile)
}

#[derive(Clone, PartialEq)]
struct Identity {
    owner: OwnerDay,
    physical: CharacterRecord,
}

/// Already current own native ordinary ready actor. Check cached singleton
/// before dedicated RR access, so unrelated/multi-role C1715 cannot trigger
/// a singleton-only read. Only own cached Id and role row read.
fn current_identity(session: &Session, services: &Services) -> Option<Identity> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || session.channel_reconnect
        || session.rejected
        || session.entry_quest_pending
        || !room.backpack_init_sent
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || room.channel_entry_area_pending
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.wisdom.is_some()
        || room.pending_story_walk.is_some()
        || room.active_dungeon_route.is_some()
        || room.settlement_started
        || room.settlement_published
        || room.siroco_chain_quest != 0
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row.state().ok()?.get("grow_type")?.as_u64() != Some(1)
        || cached.account.id != row.account_id
        || cached.characters.as_slice() != std::slice::from_ref(row)
        || !super::super::current_town_owner(session, services).ok()?
    {
        return None;
    }
    let binding = super::super::sole_ordinary_hero_owner(session, services, Some(cached))?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let (day, week) = day_week(trusted_seconds(services).ok()?)?;
    Some(Identity {
        owner: OwnerDay { binding, day, week },
        physical: row.clone(),
    })
}

fn prior_actual_login_selection(parent: &LoginState, identity: &Identity) -> bool {
    parent.active_verified.as_ref() == Some(&identity.owner)
        || parent.closed_ready.as_ref() == Some(&identity.owner)
}

fn same_current(
    session: &Session,
    services: &Services,
    identity: &Identity,
    profile: &ClosedProfile,
) -> bool {
    current_identity(session, services).as_ref() == Some(identity)
        && capture_closed(services).as_ref() == Some(profile)
}

#[derive(Default)]
pub(super) struct State {
    ready: Option<(Identity, ClosedProfile)>,
}
impl State {
    pub(super) fn retire(&mut self) {
        self.ready = None;
    }

    /// Only future actual completed closed C1715 normal acknowledgement
    /// (after existing parent publish_ready). No state can manufacture
    /// that actual selection/ready or an earlier original login. A new
    /// fresh closed owner needs its real closed C4+ready and the separate
    /// source canonical first login doc at request time.
    pub(super) fn observe_actual_closed_ready(
        &mut self,
        parent: &LoginState,
        session: &Session,
        services: &Services,
        actual_request: &[u8],
        actually_written_ack: &[u8],
    ) {
        self.retire();
        if actual_request != [0u8; 16] || actually_written_ack != [1u8, 0, 0, 0, 0] {
            return;
        }
        let Some(identity) = current_identity(session, services) else {
            return;
        };
        let Some(profile) = capture_closed(services) else {
            return;
        };
        if prior_actual_login_selection(parent, &identity)
            && same_current(session, services, &identity, &profile)
        {
            self.ready = Some((identity, profile));
        }
    }

    /// Future existing normal observation/retirement hooks only; no
    /// packets, facts or permission. Departure, invalid/raw-generation or
    /// day/owner change prevents reuse after a return without fresh ready.
    pub(super) fn observe_current(
        &mut self,
        parent: &LoginState,
        session: &Session,
        services: &Services,
    ) {
        if let Some((identity, profile)) = self.ready.as_ref()
            && (!prior_actual_login_selection(parent, identity)
                || !same_current(session, services, identity, profile))
        {
            self.retire();
        }
    }
}

/// Only exact class1 C681 closed weekly/challenge calls this. The two
/// source private hints and Fail19 are sent under the same existing
/// auction/header locks after the final current-owner reread. No write.
pub(super) fn publish_current_closed(
    writer: &mut SharedWriter,
    parent: &LoginState,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !exact_request(request) {
        return Ok(false);
    }
    let Some((identity, profile)) = state.ready.clone() else {
        return Ok(false);
    };
    if !prior_actual_login_selection(parent, &identity)
        || !same_current(session, services, &identity, &profile)
    {
        state.retire();
        return Ok(false);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("closed tree auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("closed tree mail header cache"))?;
    if !headers.is_empty() || !same_current(session, services, &identity, &profile) {
        state.retire();
        return Ok(false);
    }
    let read = || {
        services.store.closed_tree_owner_view(
            &identity.owner.binding.account,
            identity.owner.binding.character,
            identity.owner.day,
            identity.owner.week,
        )
    };
    let Ok(fresh) = read() else {
        state.retire();
        return Ok(false);
    };
    if fresh.row != identity.physical
        || session.owner_snapshot.as_ref().map(|s| s.revision) != Some(fresh.world_revision)
        || shared.as_ref() != Some(&fresh.document)
        || !same_current(session, services, &identity, &profile)
    {
        state.retire();
        return Ok(false);
    }
    let now = trusted_seconds(services)?;
    let Some(packets) = plan_closed(
        request,
        &Context {
            row: &fresh.row,
            bound_account: &identity.owner.binding.account,
            bound_role: identity.owner.binding.character,
            document: &fresh.document,
            world_revision: fresh.world_revision,
            actual_adventure_login_day: fresh.login_day,
            actual_adventure_login_days: fresh.login_days,
            profile: &profile,
            actual_current_ordinary_ready: true,
        },
        now,
    )
    .map_err(super::super::db)?
    else {
        state.retire();
        return Ok(false);
    };
    if read().ok().as_ref() != Some(&fresh)
        || !prior_actual_login_selection(parent, &identity)
        || !same_current(session, services, &identity, &profile)
    {
        state.retire();
        return Ok(false);
    }
    for packet in packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(true)
}
