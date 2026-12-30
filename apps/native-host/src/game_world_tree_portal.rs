//! A136 exact source public portal row for one genuine ordinary closed-ready
//! owner (#586). Detached pending shared registration. No Town156 admission,
//! role mutation, task, reward, generic visibility, or active C4 projection.
use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::{LiveActivityView, visibility_body},
    online_delivery::{OwnerBinding, SharedWriter},
};
use dof100_wire::MessageKey;
use flate2::{Compression, write::ZlibEncoder};
use std::{
    fs::File,
    io::{self, Read, Write},
};

const CONFIG_LIMIT: u64 = 1_048_576;
const PORTAL: u16 = 10003;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Closed,
    Active,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Profile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    kind: Kind,
}

impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }

    fn checked(raw: ActivitySnapshot, live: LiveActivityView) -> Option<Self> {
        if live.rejected || raw.revision != live.schedule.revision {
            return None;
        }
        let entry = raw.events.iter().find(|e| e.id == PORTAL)?;
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != PORTAL)
        {
            return None;
        }
        let kind = match (
            raw.master_enabled,
            entry.enabled,
            live.schedule.portal_isolated_closed,
            live.schedule.portal_isolated_active,
        ) {
            (false, _, true, false) => Kind::Closed,
            (true, true, false, true) => Kind::Active,
            _ => return None,
        };
        Some(Self { raw, live, kind })
    }
}

/// Actual existing private operator file plus immutable typed generation.
/// New profile fields are isolated read markers only; generic visibility
/// and activity action gates remain unchanged.
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if !live.schedule.portal_isolated_active && !live.schedule.portal_isolated_closed {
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
    if text.len() as u64 > CONFIG_LIMIT
        || crate::journey_schedule::JourneySchedule::from_shared_json(&text)
            .ok()
            .as_ref()
            != Some(&live.schedule)
    {
        return None;
    }
    let raw = ActivitySnapshot::parse(&text).ok()?;
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Profile::checked(raw, live)
}

#[derive(Clone, PartialEq, Eq)]
struct OwnerDay {
    binding: OwnerBinding,
    day: i32,
}

#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    closed_selection: Option<(OwnerDay, Profile)>,
    ready: Option<OwnerDay>,
}

impl State {
    /// Only successful staged C4 completion or existing ordinary prepared
    /// adoption. A failed request must never create/reset this observation.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<Profile>) {
        *self = Self::default();
        self.pending = captured
            .filter(|p| {
                p.kind == Kind::Closed && p.raw.events.iter().any(|e| e.id == PORTAL && !e.enabled)
            })
            .map(|p| (id, p));
    }

    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }

    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, old)| Some(old) != profile)
        {
            self.pending = None;
        }
        if self
            .closed_selection
            .as_ref()
            .is_some_and(|(_, old)| Some(old) != profile)
        {
            self.closed_selection = None;
        }
        if profile.is_none() {
            self.ready = None;
        }
    }
}

fn owner(session: &Session, services: &Services, selection: bool) -> Option<OwnerBinding> {
    let row = session.selected.as_ref()?;
    let room = &session.room_runtime;
    let snapshot = session.owner_snapshot.as_ref()?;
    if session.verified_mac.is_none()
        || (selection && session.town_login_ready_since.is_none())
        || (!selection && session.entry_quest_pending)
        || !room.backpack_init_sent
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.pending_story_walk.is_some()
        || room.wisdom.is_some()
        || room.active_dungeon_route.is_some()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()?
            .get("grow_type")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        || snapshot.account.id != row.account_id
        || snapshot.characters.len() != 1
    {
        return None;
    }
    let physical = &snapshot.characters[0];
    if physical.id != row.id
        || physical.account_id != row.account_id
        || (physical != row
            && crate::selection_switch::source_selected_runtime(snapshot, physical)
                .ok()
                .as_ref()
                != Some(row))
    {
        return None;
    }
    // Existing actual authenticated selected-owner registry, same bound
    // endpoint and sole same-account peer; no new store payload read.
    // This cached role snapshot comes from real successful C4, not a source
    // receipt or a new entitlement. The public N108 row has no role data.
    let binding = super::sole_ordinary_hero_owner(session, services, Some(snapshot))?;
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

fn day(services: &Services) -> Option<i32> {
    let seconds = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
    crate::journey::service_day(seconds).ok().filter(|d| *d > 0)
}

fn current(
    session: &Session,
    services: &Services,
    profile: &Profile,
    identity: &OwnerDay,
    selection: bool,
) -> bool {
    owner(session, services, selection).as_ref() == Some(&identity.binding)
        && day(services) == Some(identity.day)
        && capture_profile(services).as_ref() == Some(profile)
}

/// Called after actual successful C4 postbinding, and only establishes a
/// pending ordinary closed town baseline. Never sends or enables anything.
pub(super) fn publish_selection(session: &Session, services: &Services, state: &mut State) {
    let Some((selected, captured)) = state.pending.take() else {
        return;
    };
    if session.selected.as_ref().map(|row| row.id) != Some(selected) {
        return;
    }
    let Some(binding) = owner(session, services, true) else {
        return;
    };
    let Some(day) = day(services) else {
        return;
    };
    let identity = OwnerDay { binding, day };
    if current(session, services, &captured, &identity, true) {
        state.closed_selection = Some((identity, captured));
    }
}

fn active_body() -> io::Result<Vec<u8>> {
    // Source ActivityControl.VisibilityPacket: fixed ids sorted by id,
    // U16 count; U16 id + U8 active + three U32 parameters each, U8 extras.
    // #586 actual original decoded active exactly 78B, closed 63B.
    let ids = [414u16, 462, 482, 2449, PORTAL];
    let mut raw = Vec::with_capacity(78);
    raw.extend((ids.len() as u16).to_le_bytes());
    for id in ids {
        raw.extend(id.to_le_bytes());
        raw.push(1);
        raw.extend([0; 12]);
    }
    raw.push(0);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(&raw)?;
    z.finish()
}

/// Actual C1715 after entry readiness completion. Return true only for
/// dedicated current owner's validated portal scope so the generic publisher
/// cannot replace its view. Any unproven/active initial/mixed scope falls
/// back to the unchanged old generic visibility, never adds 10003.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
) -> io::Result<bool> {
    let Some(profile) = capture_profile(services) else {
        state.observe_profile(None);
        return Ok(false);
    };
    state.observe_profile(Some(&profile));
    let Some(binding) = owner(session, services, false) else {
        state.retire();
        return Ok(false);
    };
    let Some(day) = day(services) else {
        state.retire();
        return Ok(false);
    };
    let identity = OwnerDay { binding, day };
    if !current(session, services, &profile, &identity, false) {
        state.retire();
        return Ok(false);
    }
    if profile.kind == Kind::Closed
        && state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, captured)| old == &identity && captured == &profile)
    {
        state.ready = Some(identity.clone());
    }
    state.closed_selection = None;
    if state.ready.as_ref() != Some(&identity) {
        state.ready = None;
        return Ok(false);
    }
    let body = match profile.kind {
        Kind::Closed => visibility_body(&profile.live.schedule)?,
        Kind::Active => active_body()?,
    };
    if session.live_activity.display_changed(&body) {
        if !current(session, services, &profile, &identity, false) {
            state.retire();
            return Ok(false);
        }
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 108,
            },
            &body,
            true,
        )?;
        session.live_activity.display_published(body);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::ZlibDecoder;
    use serde_json::json;

    fn observed(master: bool, events: Vec<serde_json::Value>, generation: u64) -> Option<Profile> {
        let text =
            json!({"Revision":generation,"MasterEnabled":master,"Events":events}).to_string();
        let raw = ActivitySnapshot::parse(&text).unwrap();
        let schedule = crate::journey_schedule::JourneySchedule::from_shared_json(&text).unwrap();
        Profile::checked(
            raw,
            LiveActivityView {
                schedule,
                generation,
                rejected: false,
            },
        )
    }
    fn portal(enabled: bool) -> serde_json::Value {
        json!({"Id":PORTAL,"Name":"Portal","Enabled":enabled})
    }
    fn dust(enabled: bool) -> serde_json::Value {
        json!({"Id":2403,"Name":"Dust","Enabled":enabled})
    }

    #[test]
    fn isolated_portal_is_only_dedicated_public_row() {
        let closed = observed(false, vec![portal(false), dust(false)], 1).unwrap();
        let enabled = observed(true, vec![portal(true), dust(false)], 2).unwrap();
        let master_closed = observed(false, vec![portal(true), dust(false)], 3).unwrap();
        assert!(master_closed.kind == Kind::Closed);
        assert_eq!(
            visibility_body(&closed.live.schedule).unwrap(),
            visibility_body(&master_closed.live.schedule).unwrap()
        );
        assert_eq!(
            visibility_body(&closed.live.schedule).unwrap(),
            visibility_body(&enabled.live.schedule).unwrap()
        );
        let decode = |body: Vec<u8>| {
            let mut raw = Vec::new();
            ZlibDecoder::new(body.as_slice())
                .read_to_end(&mut raw)
                .unwrap();
            raw
        };
        let before = decode(visibility_body(&closed.live.schedule).unwrap());
        let after = decode(active_body().unwrap());
        assert_eq!(before.len(), 63);
        assert_eq!(after.len(), 78);
        assert_eq!(&after[..2], &5u16.to_le_bytes());
        assert_eq!(&after[2..62], &before[2..62]);
        assert_eq!(&after[62..64], &PORTAL.to_le_bytes());
        assert_eq!(after[64], 1);
        assert_eq!(&after[65..], &[0; 13]);
    }

    #[test]
    fn mixed_or_initial_active_profile_never_mints_closed_baseline() {
        for p in [
            observed(true, vec![portal(true), dust(true)], 1),
            observed(true, vec![portal(true)], 2),
            observed(
                true,
                vec![
                    portal(true),
                    dust(false),
                    json!({"Id":601,"Name":"Pixel","Enabled":true}),
                ],
                3,
            ),
            observed(false, vec![portal(true), dust(true)], 4),
            observed(
                true,
                vec![
                    json!({"Id":PORTAL,"Name":"Portal","Enabled":true,"StartUtc":"2026-01-01T00:00:00Z"}),
                    dust(false),
                ],
                5,
            ),
        ] {
            assert!(p.is_none());
        }
        let mut state = State::default();
        // Original #586 retains Enabled=true while master closes. This
        // valid observed close can preserve a previously verified baseline,
        // but does not mint the factory-disabled initial C4 prerequisite.
        state.completed_selection(1, observed(false, vec![portal(true), dust(false)], 6));
        assert!(state.pending.is_none() && state.ready.is_none());
        state.completed_selection(1, observed(true, vec![portal(true), dust(false)], 6));
        assert!(state.pending.is_none() && state.ready.is_none());
        state.completed_selection(1, observed(false, vec![portal(false), dust(false)], 7));
        assert!(state.pending.is_some() && state.ready.is_none());
        let active = observed(true, vec![portal(true), dust(false)], 8).unwrap();
        state.observe_profile(Some(&active));
        assert!(state.pending.is_none() && state.ready.is_none());
        state.retire();
        assert!(
            state.pending.is_none() && state.closed_selection.is_none() && state.ready.is_none()
        );
    }
}
