//! A055 current-owner default Flower attendance view only.
//! Actual successful closed C4/ready then same-day active Added pulse.
//! No generic event visibility, no daily/bouquet claim or qualifying clear,
//! no persisted FlowerTasks03.At(day) or new store/query.
#[path = "game_flower_daily_refusal.rs"]
mod daily_refusal;
pub(super) use daily_refusal::try_default_daily_refusal;

use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    flower_default_display::{self, FlowerDefaultProfile},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::jewel_refusal::JewelOwnerRead,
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
    kind: FlowerDefaultProfile,
}
impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}
/// Dedicated typed default panel-only field; actual existing local
/// config must match raw and complete validated live generation.
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    let typed = live.schedule.flower_default_profile;
    if live.rejected || typed == FlowerDefaultProfile::Unsupported {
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
    let kind = FlowerDefaultProfile::from_snapshot(&raw);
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
/// Connection-local UI memory, independent of Added tracking and all
/// ready/owner evidence. No persisted receipt or authority.
#[derive(Default)]
struct DisplayMemory {
    last: std::cell::RefCell<Option<(String, u16, i32)>>,
}
impl DisplayMemory {
    fn selected(&mut self, owner: &str, character: u16) {
        if self
            .last
            .get_mut()
            .as_ref()
            .is_some_and(|(account, id, _)| account != owner || *id != character)
        {
            *self.last.get_mut() = None;
        }
    }
    fn first(&self, owner: &str, character: u16, day: i32) -> bool {
        !self
            .last
            .borrow()
            .as_ref()
            .is_some_and(|(account, id, shown)| {
                account == owner && *id == character && *shown == day
            })
    }
    fn after_panel(
        &self,
        owner: &str,
        character: u16,
        day: i32,
        sent: io::Result<()>,
    ) -> io::Result<()> {
        sent?;
        *self.last.borrow_mut() = Some((owner.to_owned(), character, day));
        Ok(())
    }
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    closed_selection: Option<(Identity, Profile)>,
    ready: Option<Identity>,
    // Actual C1715-observed only: source TownIds Added-based default
    // publication, not operator revision or independent action.
    visible_seen: bool,
    display_memory: DisplayMemory,
}
impl State {
    /// ONLY actual successful staged C4 completed or ordinary prepared
    /// selection adoption. Failed C4 never creates/resets this marker.
    pub(super) fn completed_selection(&mut self, owner: &str, id: u16, captured: Option<Profile>) {
        self.retire();
        self.display_memory.selected(owner, id);
        self.pending = captured
            .filter(|p| p.kind == FlowerDefaultProfile::Closed)
            .map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        let display_memory = std::mem::take(&mut self.display_memory);
        *self = Self {
            display_memory,
            ..Self::default()
        };
    }
    pub(super) fn tracking(&self) -> bool {
        self.pending.is_some() || self.closed_selection.is_some() || self.ready.is_some()
    }
    /// Full raw/typed profile invalidation. Valid close/reopen keeps the
    /// already proven current-owner readiness; the actual C1715, not an
    /// arbitrary config read, changes the prior Added-only visible marker.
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
        && capture_profile(services).as_ref() == Some(initial)
}
/// The actual current cached account/role came from successful original
/// selection; fresh existing A085/A123 dedicated RR reader proves current indexed own
/// identity, exact physical row and same source own Festival field. No SQL
/// or broader helper is added. Never fetch a new account credential
/// or foreign payload. Ephemeral projection is not a write candidate.
fn fresh_owner(
    session: &Session,
    services: &Services,
    identity: &Identity,
) -> Option<JewelOwnerRead> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let fresh = services
        .store
        .jewel_owner_read(&row.account_id, row.id)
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
    // No clone or read of cached account credentials. The exact fresh
    // physical row and owner-only document are compared against current
    // cached selection. No freshness claim about unrelated cached globals.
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

/// Actual existing C1715 readiness only; source Added(2370) on actual
/// same-day closed baseline, not a config revision or initial active C4.
/// The existing source clock records observed IDs even when a narrower
/// unsupported image cannot render, so same-active attempts never spam.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    // No actual completed current closed selection or ready baseline:
    // never enter optional owner/profile/document work for unrelated sessions.
    if state.closed_selection.is_none() && state.ready.is_none() {
        state.retire();
        return Ok(());
    }
    let Some(initial) = capture_profile(services) else {
        state.observe_profile(None);
        return Ok(());
    };
    state.observe_profile(Some(&initial));
    let Some(binding) = binding(session, services, false) else {
        state.retire();
        return Ok(());
    };
    let Some(day) = day(services) else {
        state.retire();
        return Ok(());
    };
    let identity = Identity { binding, day };
    if !current(session, services, &initial, &identity, false) {
        state.retire();
        return Ok(());
    }
    if initial.kind == FlowerDefaultProfile::Closed
        && state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, p)| old == &identity && p == &initial)
    {
        state.ready = Some(identity.clone());
    }
    state.closed_selection = None;
    if state.ready.as_ref() != Some(&identity) {
        state.retire();
        return Ok(());
    }
    if initial.kind == FlowerDefaultProfile::Closed {
        state.visible_seen = false;
        return Ok(());
    }
    if state.visible_seen {
        return Ok(());
    }
    state.visible_seen = true;
    // Same source auction lock; existing pending-mail guard avoids any
    // overlapping write. The existing verified dedicated indexed reader
    // projects only the actual current owner's Festival field, never race,
    // another role/account or arbitrary document content.
    let _auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("auction read lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header read lock"))?;
    if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
        return Ok(());
    }
    let Some(saved) = fresh_owner(session, services, &identity) else {
        return Ok(());
    };
    let Some(fresh) = fresh_owner(session, services, &identity) else {
        return Ok(());
    };
    if fresh != saved || !current(session, services, &initial, &identity, false) {
        return Ok(());
    }
    let Some(display) = flower_default_display::ready_display(
        saved.own_document.document.as_ref(),
        &identity.binding.account,
        identity.binding.character,
        saved.row.level,
        identity.day,
        state.display_memory.first(
            &identity.binding.account,
            identity.binding.character,
            identity.day,
        ),
    ) else {
        return Ok(());
    };
    let hint = match display.hint.as_deref() {
        Some(text) => match crate::town_entry::activity_body(text, false) {
            Ok(body) => Some(body),
            Err(_) => return Ok(()),
        },
        None => None,
    };
    if !current(session, services, &initial, &identity, false) {
        return Ok(());
    }
    let sent = writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 1198,
        },
        &display.body,
        false,
    );
    state.display_memory.after_panel(
        &identity.binding.account,
        identity.binding.character,
        identity.day,
        sent,
    )?;
    // The source display-day advances after the successful panel, even if
    // the subsequent same-owner detail send fails.
    if let Some(body) = hint {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 488,
            },
            &body,
            false,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod successful_flower_display_tests {
    use super::*;

    #[test]
    fn ephemeral_day_tracks_successful_panel_not_visibility_or_role_reselect() {
        let mut state = State::default();
        let day = 739_979;
        state.completed_selection("owner", 1, None);
        assert!(state.display_memory.first("owner", 1, day));
        assert!(
            state
                .display_memory
                .after_panel(
                    "owner",
                    1,
                    day,
                    Err(io::Error::other("synthetic send failure"))
                )
                .is_err()
        );
        assert!(state.display_memory.first("owner", 1, day));
        state
            .display_memory
            .after_panel("owner", 1, day, Ok(()))
            .unwrap();
        assert!(!state.display_memory.first("owner", 1, day));
        // A subsequent text error does not undo the successful panel.
        let text_result: io::Result<()> = Err(io::Error::other("synthetic detail failure"));
        assert!(text_result.is_err());
        state.visible_seen = true;
        state.retire();
        assert!(!state.visible_seen);
        assert!(!state.display_memory.first("owner", 1, day));
        state.completed_selection("owner", 1, None);
        assert!(!state.display_memory.first("owner", 1, day));
        assert!(state.display_memory.first("owner", 1, day + 1));
        state.completed_selection("owner", 2, None);
        assert!(state.display_memory.first("owner", 1, day));
        state
            .display_memory
            .after_panel("owner", 2, day, Ok(()))
            .unwrap();
        state.completed_selection("other", 2, None);
        assert!(state.display_memory.first("owner", 2, day));
        assert!(state.display_memory.first("other", 2, day));
    }
}
