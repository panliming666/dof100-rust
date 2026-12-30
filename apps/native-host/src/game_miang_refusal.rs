//! Detached F212/F213–217 private ordinary current-owner refusal bridge.
//! Private child of game in held candidate only. No generic N108, state mutation,
//! positive Miang preview, placed/funding/entry, RNG or admission. This
//! proposal is valid only while the actual native host has no positive
//! Miang preview/run or funding/session route (current b6abba4 host has
//! none); if any is later added, an actual independently proven empty
//! preview/funding/run runtime guard is mandatory before registration.
//! Marker is current actual C4/C1715 lifecycle only, never client-provided
//! permission, not an actual source receipt or proof of full Miang scope.
use super::{Services, Session};
use crate::{
    live_activity_schedule::LiveActivityView,
    miang_no_input_refusal::{
        self, MiangRefusalContext, MiangRefusalObservation, MiangRefusalProfile,
    },
    online_delivery::{OwnerBinding, SharedWriter},
    store::miang_refusal::MiangOwnerRead,
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};

const CONFIG_LIMIT: u64 = 1_048_576;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Profile {
    observation: MiangRefusalObservation,
    live: LiveActivityView,
}
impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}

/// Existing full typed parser equality plus separately exact raw only2535.
/// No generic visibility or arbitrary profile access. Bounded actual
/// local operator file and full observed generation recheck.
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected || live.schedule.miang_refusal_profile == MiangRefusalProfile::Unsupported {
        return None;
    }
    let path = services.activity_file.as_ref()?;
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > CONFIG_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let observation = MiangRefusalObservation::checked(&text, &live)?;
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Some(Profile { observation, live })
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    closed_selection: Option<(Identity, Profile)>,
    ready: Option<Identity>,
}
impl State {
    /// ONLY actual successful staged C4 completed or ordinary prepared
    /// selection adoption. Failed C4 never creates/resets this marker.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<Profile>) {
        *self = Self::default();
        self.pending = captured
            .filter(|p| p.observation.is_closed())
            .map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    /// Full raw/typed profile invalidation. Valid close/reopen keeps the
    /// already proven current-owner readiness. No event publication is
    /// ever triggered by this observer.
    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, p)| Some(p) != profile)
        {
            self.pending = None;
        }
        if self
            .closed_selection
            .as_ref()
            .is_some_and(|(_, p)| Some(p) != profile)
        {
            self.closed_selection = None;
        }
        if profile.is_none() {
            self.retire();
        }
    }
}
fn now(services: &Services) -> Option<i64> {
    i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()
}
fn day(services: &Services) -> Option<i32> {
    crate::journey::service_day(now(services)?)
        .ok()
        .filter(|d| *d > 0)
}
fn binding(session: &Session, services: &Services, selection: bool) -> Option<OwnerBinding> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || (selection && session.town_login_ready_since.is_none())
        || (!selection && session.entry_quest_pending)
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
        || room.active_dungeon_route.is_some()
        || room.pending_story_walk.is_some()
        || room.wisdom.is_some()
        || room.settlement_started
        || room.settlement_published
        || room.siroco_chain_quest != 0
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row.state().ok()?.get("grow_type")?.as_u64() != Some(1)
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
    Some(binding)
}
fn current(
    session: &Session,
    services: &Services,
    initial: &Profile,
    identity: &Identity,
    selection: bool,
) -> bool {
    binding(session, services, selection).as_ref() == Some(&identity.binding)
        && day(services) == Some(identity.day)
        && capture_profile(services).is_some_and(|p| {
            p.observation.same_command(&initial.observation) && p.live == initial.live
        })
}
/// The actual current cached account/role came from successful original
/// selection; fresh dedicated RR SQL proves current indexed own identity,
/// exact physical row. Never fetch a new account credential
/// or foreign payload. Ephemeral projection is not a write candidate.
fn fresh_owner(
    session: &Session,
    services: &Services,
    identity: &Identity,
) -> Option<MiangOwnerRead> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let fresh = services
        .store
        .miang_owner_read(&row.account_id, row.id)
        .ok()?;
    if fresh.account_id != identity.binding.account
        || fresh.row.id != identity.binding.character
        || fresh.revision < cached.revision
        || cached.account.id != fresh.account_id
        || cached.characters.as_slice() != std::slice::from_ref(&fresh.row)
        || (fresh.row != *row
            && crate::selection_switch::source_selected_runtime(cached, &fresh.row)
                .ok()
                .as_ref()
                != Some(row))
        || super::sole_ordinary_hero_owner(session, services, Some(cached)).as_ref()
            != Some(&identity.binding)
    {
        return None;
    }
    // No clone or read of cached account credentials. The exact fresh
    // physical row is compared against current cached selection. No
    // freshness claim or read of unrelated cached global payload.
    Some(fresh)
}

pub(super) fn publish_selection(session: &Session, services: &Services, state: &mut State) {
    let Some((id, captured)) = state.pending.take() else {
        return;
    };
    if session.selected.as_ref().map(|r| r.id) != Some(id) {
        return;
    }
    let Some(binding) = binding(session, services, true) else {
        return;
    };
    let Some(day) = day(services) else {
        return;
    };
    let identity = Identity { binding, day };
    if current(session, services, &captured, &identity, true) {
        state.closed_selection = Some((identity, captured));
    }
}

/// Actual C1715 after completed entry readiness only. No packets, event
/// visibility or activity admission are produced by this observer.
pub(super) fn observe_ready(session: &Session, services: &Services, state: &mut State) {
    let Some(initial) = capture_profile(services) else {
        state.observe_profile(None);
        return;
    };
    state.observe_profile(Some(&initial));
    let Some(binding) = binding(session, services, false) else {
        state.retire();
        return;
    };
    let Some(day) = day(services) else {
        state.retire();
        return;
    };
    let identity = Identity { binding, day };
    if !current(session, services, &initial, &identity, false) {
        state.retire();
        return;
    }
    if initial.observation.is_closed()
        && state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, p)| old == &identity && p == &initial)
    {
        let valid = (|| {
            let _auction = services.auction.lock().ok()?;
            let headers = services.pending_mail_headers.lock().ok()?;
            if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
                return None;
            }
            let fresh = fresh_owner(session, services, &identity)?;
            if !current(session, services, &initial, &identity, false) {
                return None;
            }
            Some(fresh)
        })()
        .is_some();
        if valid {
            state.ready = Some(identity.clone());
        }
    }
    state.closed_selection = None;
    if state.ready.as_ref() != Some(&identity) {
        state.retire();
    }
}

/// Only the exact fixed source-tested no-input cases. All positive or
/// unspecified forms return false and stay on the pre-existing path so
/// this code cannot enable a new route or broad parser. The current host
/// lacks any positive Miang preview/funding/run mutation; under the
/// verified ordinary current Town lifecycle and absent held inputs these
/// cases cannot change an actual preview. Re-evaluate if any such route
/// is later added. No future registration without independent review.
pub(super) fn try_no_input_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !miang_no_input_refusal::exact_request(opcode, body) {
        return Ok(false);
    }
    let Some(initial) = capture_profile(services) else {
        state.observe_profile(None);
        return Ok(false);
    };
    state.observe_profile(Some(&initial));
    let Some(binding) = binding(session, services, false) else {
        state.retire();
        return Ok(false);
    };
    let Some(day) = day(services) else {
        state.retire();
        return Ok(false);
    };
    let identity = Identity { binding, day };
    if state.ready.as_ref() != Some(&identity)
        || !current(session, services, &initial, &identity, false)
    {
        state.retire();
        return Ok(false);
    }
    // Existing shared read boundary, never writes/normalizes a document.
    let _auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("auction read lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header read lock"))?;
    if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
        return Ok(false);
    }
    let Some(saved) = fresh_owner(session, services, &identity) else {
        return Ok(false);
    };
    let Some(now) = now(services) else {
        return Ok(false);
    };
    if crate::journey::service_day(now).ok() != Some(identity.day) {
        return Ok(false);
    }
    let Some(projection) = session.owner_snapshot.as_ref() else {
        return Ok(false);
    };
    let Ok(Some(packets)) = miang_no_input_refusal::plan_exact_refusal(
        opcode,
        body,
        &MiangRefusalContext {
            snapshot: projection,
            physical: &saved.row,
            runtime: &session.room_runtime,
            now,
            observation: &initial.observation,
        },
    ) else {
        return Ok(false);
    };
    let Some(fresh) = fresh_owner(session, services, &identity) else {
        return Ok(false);
    };
    if fresh != saved || !current(session, services, &initial, &identity, false) {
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
