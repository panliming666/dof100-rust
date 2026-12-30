//! Detached A051 private current-owner history refusal, no registration.
//! Existing closed-ready C4/C1715 merely establish real own readiness;
//! no activity panel, active pulse, history/race read, wager or storage write.
//! Future private child of game and future dedicated typed profile field.
use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    knight_history_denial::{self, KnightHistoryProfile},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::knight_history_denial::KnightOwnerRead,
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};
const CONFIG_LIMIT: u64 = 1_048_576;
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Profile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    kind: KnightHistoryProfile,
}
impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}
/// Strict raw + actual parsed live generation. Future dedicated typed
/// refusal-only field must never affect generic activity visibility.
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    let typed = live.schedule.knight_history_profile;
    if live.rejected || typed == KnightHistoryProfile::Unsupported {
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
    let parsed = crate::journey_schedule::JourneySchedule::from_shared_json(&text).ok()?;
    let raw = ActivitySnapshot::parse(&text).ok()?;
    let kind = KnightHistoryProfile::from_snapshot(&raw);
    if parsed != live.schedule
        || raw.revision != live.schedule.revision
        || kind != typed
        || services.journey_schedule.refresh().ok()? != live
    {
        return None;
    }
    Some(Profile { raw, live, kind })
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
            .filter(|p| p.kind == KnightHistoryProfile::Closed)
            .map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    /// Full raw/typed profile invalidation. Valid close/reopen keeps the
    /// already proven current-owner readiness. No config observation
    /// implies an active C1715, history or eligibility.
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
        && capture_profile(services).as_ref() == Some(initial)
}
/// Dedicated current own physical row only; no world/document or race
/// table, account credentials or unrelated account/role payload.
fn fresh_owner(
    session: &Session,
    services: &Services,
    identity: &Identity,
) -> Option<KnightOwnerRead> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let fresh = services
        .store
        .knight_history_owner_read(&row.account_id, row.id)
        .ok()?;
    if fresh.account_id != identity.binding.account
        || fresh.row.id != identity.binding.character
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
    if current(session, services, &captured, &identity, true)
        && fresh_owner(session, services, &identity).is_some()
        && current(session, services, &captured, &identity, true)
    {
        state.closed_selection = Some((identity, captured));
    }
}

/// Actual completed current C1715 ready hook only. Never calls the
/// original separate active Knight refresh/settlement path, never emits
/// an activity packet. Only a prior successful closed C4 can establish
/// the closed-ready proof; subsequent valid active/closed observations
/// keep an already established same current identity and service day.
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
    if initial.kind == KnightHistoryProfile::Closed
        && state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, p)| old == &identity && p == &initial)
        && fresh_owner(session, services, &identity).is_some()
        && current(session, services, &initial, &identity, false)
    {
        state.ready = Some(identity.clone());
    }
    state.closed_selection = None;
    if state.ready.as_ref() != Some(&identity) {
        state.retire();
    }
}

/// Future C1287 ONLY, under the existing serialized current owner command
/// guard, before generic post-processing or any event/race history lookup.
/// False preserves existing closed/unsupported behavior. No new grant,
/// no history lookup or positive response, no write or retry.
pub(super) fn try_history_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !request.is_empty() && request != [0; 13] && request != [0] {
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
    let Some(saved) = fresh_owner(session, services, &identity) else {
        return Ok(false);
    };
    if saved.row.level != 1 || !current(session, services, &initial, &identity, false) {
        return Ok(false);
    }
    let Ok(Some(packets)) = knight_history_denial::exact_lv1_history_refusal(1, request) else {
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
