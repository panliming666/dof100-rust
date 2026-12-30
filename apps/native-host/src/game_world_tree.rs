//! A122 detached actual-owner bridge for the source first same-day Tree
//! login and read-only default panel. Not registered. The future shared
//! caller must supply the exact typed isolated 4182 profile fields, issue
//! selection markers only after real successful C4, and provide the
//! dedicated indexed owner snapshot store method; no other activity gate.
#[path = "game_world_tree_closed_refusal.rs"]
mod closed_refusal;
use super::{Services, Session, db};
use crate::{
    activity_control::ActivitySnapshot,
    festival::NativeFestivalCatalog,
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    world_tree_login::{self, WorldTreeScope},
};
use dof100_wire::MessageKey;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read},
};

const CONFIG_LIMIT: u64 = 1_048_576;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Closed,
    Active,
}

/// Raw and freshly validated typed live observation; neither a request nor
/// a stored Tree record can manufacture this. Future shared schedule adds
/// only the two exact isolated flags named below, default false elsewhere.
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
}

pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected {
        return None;
    }
    let path = services.activity_file.as_ref()?;
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut raw = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut raw).ok()?;
    if raw.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let raw = ActivitySnapshot::parse(&raw).ok()?;
    let entry = raw.events.iter().find(|e| e.id == 4182)?;
    if raw.revision != live.schedule.revision
        || entry.start_utc.is_some()
        || entry.end_utc.is_some()
        || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
        || raw.events.iter().any(|e| e.enabled && e.id != 4182)
    {
        return None;
    }
    let kind = match (
        raw.master_enabled,
        entry.enabled,
        live.schedule.world_tree_isolated_closed,
        live.schedule.world_tree_isolated_active,
    ) {
        (false, false, true, false) => Kind::Closed,
        (true, true, false, true) => Kind::Active,
        _ => return None,
    };
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Some(Profile { raw, live, kind })
}

#[derive(Clone, PartialEq, Eq)]
struct OwnerDay {
    binding: OwnerBinding,
    day: i32,
    week: i32,
}
struct Selected {
    id: u16,
    captured: Profile,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<Selected>,
    closed_selection: Option<(OwnerDay, Profile)>,
    closed_ready: Option<OwnerDay>,
    active_verified: Option<OwnerDay>,
    active_seen: bool,
    refusal: closed_refusal::State,
}

impl State {
    /// Only successful staged completed C4 or ordinary prepared adoption
    /// can call this. Failed C4 must never erase an existing baseline.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<Profile>) {
        *self = Self::default();
        self.pending = captured.map(|captured| Selected { id, captured });
    }
    /// Only actual selected actor retirement (C7, disconnect, replacement)
    /// may clear the current selection. No client input invokes it directly.
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    /// Observe every actual profile change/rejection. No packets, no new
    /// fact. Same-active revision is never an original Added transition.
    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if profile.map(|p| p.kind) != Some(Kind::Closed) {
            self.refusal.retire();
        }
        // An observed changed/rejected profile invalidates a still-pending
        // successful C4 marker and an unconfirmed closed selection even
        // if the same raw configuration later returns.
        if self
            .pending
            .as_ref()
            .is_some_and(|selected| profile != Some(&selected.captured))
        {
            self.pending = None;
        }
        if self
            .closed_selection
            .as_ref()
            .is_some_and(|(_, captured)| profile != Some(captured))
        {
            self.closed_selection = None;
        }
        match profile.map(|p| p.kind) {
            Some(Kind::Closed) => self.active_seen = false,
            Some(Kind::Active) => {}
            None => {
                self.closed_selection = None;
                self.closed_ready = None;
                self.active_verified = None;
                // Unknown is not an observed closed baseline.
                self.active_seen = true;
            }
        }
    }
}

fn trusted_seconds(services: &Services) -> io::Result<i64> {
    i64::try_from(services.clock.unix_millis()? / 1000).map_err(|_| db(StoreError::InvalidRecord))
}

fn day_week(seconds: i64) -> Option<(i32, i32)> {
    let day = crate::journey::service_day(seconds).ok()?;
    let week = day.checked_sub(3).map(|d| d / 7).filter(|v| *v > 0)?;
    Some((day, week))
}

/// Genuine current authenticated owner, prior actual C4 TownBurst for the
/// source fact versus actual completed C1715 readiness for the read path.
/// The dedicated future RR read is aggregate singleton + exact indexed own
/// account/slot0 only, not the all-role account_snapshot method.
fn owner(
    session: &Session,
    services: &Services,
    selection: bool,
) -> Option<(OwnerBinding, NativeAccountSnapshot, CharacterRecord)> {
    let row = session.selected.as_ref()?;
    let room = &session.room_runtime;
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
        || room.wisdom.is_some()
        || room.pending_story_walk.is_some()
        || room.active_dungeon_route.is_some()
        || !super::current_town_owner(session, services).ok()?
    {
        return None;
    }
    let binding = super::sole_ordinary_hero_owner(session, services, None)?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let snapshot = services
        .store
        .world_tree_owner_snapshot(&row.account_id)
        .ok()?;
    if snapshot.account.id != binding.account
        || snapshot.characters.as_slice() != std::slice::from_ref(row)
        || super::sole_ordinary_hero_owner(session, services, Some(&snapshot))? != binding
    {
        return None;
    }
    let physical = snapshot.characters[0].clone();
    Some((binding, snapshot, physical))
}

fn same_owner(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) -> bool {
    a.revision == b.revision
        && a.globals == b.globals
        && a.characters == b.characters
        && a.account.id == b.account.id
        && a.account.created == b.account.created
        && a.account.password_hash == b.account.password_hash
        && a.account.other == b.account.other
}

fn stable(
    session: &Session,
    services: &Services,
    profile: &Profile,
    identity: &OwnerDay,
    snapshot: &NativeAccountSnapshot,
    selection: bool,
) -> io::Result<bool> {
    let Some((fresh_binding, fresh, _)) = owner(session, services, selection) else {
        return Ok(false);
    };
    Ok(fresh_binding == identity.binding
        && same_owner(&fresh, snapshot)
        && capture_profile(services).as_ref() == Some(profile)
        && day_week(trusted_seconds(services)?) == Some((identity.day, identity.week)))
}

fn cache_compatible(saved: &JourneyDocument, shared: &Option<JourneyDocument>) -> bool {
    shared.as_ref().is_none_or(|cache| {
        cache == saved
            || (saved.revision == 0
                && saved.document.is_none()
                && cache.revision == 0
                && crate::journey::NativeJourneyCatalog::pinned()
                    .and_then(|catalog| catalog.document(None))
                    .ok()
                    .as_ref()
                    == cache.document.as_ref()
                && cache.document.is_some())
    })
}

fn send_panel(writer: &mut SharedWriter, body: &[u8; 238]) -> io::Result<()> {
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2163,
        },
        body,
        false,
    )
}

/// Actual completed source C4 only, called once after existing real actor
/// adoption and peer binding. Source #604 records one actual same-day Tree
/// fact then displays it; #553 closed preparation records nothing.
pub(super) fn publish_selection(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    let Some(selected) = state.pending.take() else {
        return Ok(());
    };
    let Some(initial) = capture_profile(services) else {
        return Ok(());
    };
    if selected.captured != initial {
        return Ok(());
    }
    // Do not reuse a failed active login as a default read baseline.
    state.active_seen = initial.kind == Kind::Active;
    let Some((binding, snapshot, row)) = owner(session, services, true) else {
        return Ok(());
    };
    if row.id != selected.id {
        return Ok(());
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("world tree auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("world tree mail header cache"))?;
    if !headers.is_empty() {
        return Ok(());
    }
    let seconds = trusted_seconds(services)?;
    let Some((day, week)) = day_week(seconds) else {
        return Ok(());
    };
    let identity = OwnerDay { binding, day, week };
    if !stable(session, services, &initial, &identity, &snapshot, true)? {
        return Ok(());
    }
    if initial.kind == Kind::Closed {
        // Closed source selection supplies only a potential baseline. A real
        // stable closed C1715 still must complete before default visibility.
        state.closed_selection = Some((identity, initial));
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    if !cache_compatible(&saved, &shared) {
        return Ok(());
    }
    let Ok(Some(scope)) =
        WorldTreeScope::checked(&snapshot, &row, &snapshot.characters, seconds, true, true)
    else {
        return Ok(());
    };
    let Ok(Some(plan)) = world_tree_login::plan_login(&scope, &saved, true) else {
        return Ok(());
    };
    if plan.owner != row.account_id
        || plan.role != row.id
        || plan.day != day
        || plan.week != week
        || !stable(session, services, &initial, &identity, &snapshot, true)?
    {
        return Ok(());
    }
    let confirmed = match plan.write {
        Some(write) => match services.store.commit_world_tree_login_current(write) {
            Ok(committed) => {
                // A known successful transaction is already durable. Keep
                // the cache on its real returned document even if the
                // expected projection invariant fails; never publish it
                // on that failure or leave the old cached state behind.
                *shared = Some(committed.clone());
                if saved.revision.checked_add(1) != Some(committed.revision)
                    || world_tree_login::read_body(&scope, &committed, true, false)
                        .ok()
                        .flatten()
                        != Some(plan.body)
                {
                    return Ok(());
                }
                committed
            }
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => {
                let Ok(fresh) = services.store.load_journey_document() else {
                    return Ok(());
                };
                if fresh != saved
                    || !stable(session, services, &initial, &identity, &snapshot, true)?
                {
                    return Ok(());
                }
                // A definite source save failure does not establish the
                // positive fact; keep the valid preexisting canonical cache
                // rather than materializing rev0/None. No positive packet.
                return Ok(());
            }
        },
        None => saved,
    };
    // Even a legitimate durable commit is not published after displacement
    // or changed profile/day. The fact remains stored; no retries or seed.
    drop(headers);
    drop(shared);
    if !stable(session, services, &initial, &identity, &snapshot, true)?
        || services.store.load_journey_document().ok().as_ref() != Some(&confirmed)
        || !stable(session, services, &initial, &identity, &snapshot, true)?
    {
        return Ok(());
    }
    send_panel(writer, &plan.body)?;
    state.active_verified = Some(identity);
    Ok(())
}

/// Actual C1715 read boundary. Same-day Added only, no generic N108,
/// day/week rollover or active C4 fallback. Newly ready closed actor can
/// establish default eligibility only from a stable actual closed C4.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    let Some(initial) = capture_profile(services) else {
        state.observe_profile(None);
        return Ok(());
    };
    state.observe_profile(Some(&initial));
    let Some((binding, snapshot, row)) = owner(session, services, false) else {
        return Ok(());
    };
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("world tree auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("world tree mail header cache"))?;
    if !headers.is_empty() {
        return Ok(());
    }
    let seconds = trusted_seconds(services)?;
    let Some((day, week)) = day_week(seconds) else {
        return Ok(());
    };
    let identity = OwnerDay { binding, day, week };
    if !stable(session, services, &initial, &identity, &snapshot, false)? {
        return Ok(());
    }
    if initial.kind == Kind::Closed {
        if state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, profile)| old == &identity && profile == &initial)
        {
            state.closed_ready = Some(identity);
        }
        state.closed_selection = None;
        return Ok(());
    }
    // If activation arrived before first readiness, the prior closed C4
    // cannot establish a default panel. Never recover it from a failed C4.
    state.closed_selection = None;
    if state.active_seen {
        return Ok(());
    }
    state.active_seen = true;
    let closed = state.closed_ready.as_ref() == Some(&identity);
    let active = state.active_verified.as_ref() == Some(&identity);
    if !closed && !active {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    if !cache_compatible(&saved, &shared) {
        return Ok(());
    }
    let Ok(Some(scope)) =
        WorldTreeScope::checked(&snapshot, &row, &snapshot.characters, seconds, true, true)
    else {
        return Ok(());
    };
    let Ok(Some(body)) = world_tree_login::read_body(&scope, &saved, true, closed) else {
        return Ok(());
    };
    if !stable(session, services, &initial, &identity, &snapshot, false)? {
        return Ok(());
    }
    send_panel(writer, &body)
}

/// A126 consumes no new authority: actual exact closed C1715 only after
/// the existing parent has published/observed its actual ready.
pub(super) fn observe_closed_refusal_ready(
    session: &Session,
    services: &Services,
    state: &mut State,
    class_one: bool,
    request: &[u8],
    written_ack: &[u8],
) {
    let mut refusal = std::mem::take(&mut state.refusal);
    if class_one {
        refusal.observe_actual_closed_ready(state, session, services, request, written_ack);
    } else {
        refusal.retire();
    }
    state.refusal = refusal;
}

pub(super) fn observe_closed_refusal_owner(
    session: &Session,
    services: &Services,
    state: &mut State,
) {
    let mut refusal = std::mem::take(&mut state.refusal);
    refusal.observe_current(state, session, services);
    state.refusal = refusal;
}

pub(super) fn try_closed_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    let mut refusal = std::mem::take(&mut state.refusal);
    let result = closed_refusal::publish_current_closed(
        writer,
        state,
        session,
        services,
        &mut refusal,
        request,
    );
    state.refusal = refusal;
    result
}

/// Future mailbox selection support-clone gate only. Compare the actual raw
/// selected owner's whole normalized Festival before any other support
/// adjustment. A prior-day canonical first fact is a normal role archive,
/// never a current activity rollover or an account/role authorization.
pub(crate) fn exact_prior_first_tree_archive(
    row: &CharacterRecord,
    raw_owner_festival: &Value,
    normalized_festival: &Value,
    now_seconds: i64,
) -> bool {
    if row.id == 0
        || row.account_id.is_empty()
        || row.level != 1
        || row.job != 2
        || row.slot != 0
        || row
            .state()
            .ok()
            .and_then(|state| state.get("grow_type").and_then(Value::as_u64))
            != Some(1)
        || raw_owner_festival != normalized_festival
    {
        return false;
    }
    let Some((today, _)) = day_week(now_seconds) else {
        return false;
    };
    let Some(day) = raw_owner_festival["Tree"]["Day"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
    else {
        return false;
    };
    let Some(week) = day.checked_sub(3).map(|v| v / 7).filter(|v| *v > 0) else {
        return false;
    };
    if day > today {
        return false;
    }
    let Ok(catalog) = NativeFestivalCatalog::pinned() else {
        return false;
    };
    let Ok(mut exact) = catalog.normalize_account(None) else {
        return false;
    };
    if catalog.require_supported(&exact).is_err() {
        return false;
    }
    exact["Tree"]["Day"] = json!(day);
    exact["Tree"]["Week"] = json!(week);
    exact["Tree"]["LastLogin"] = json!(day);
    exact["Tree"]["LoginAll"] = json!(1);
    exact["Tree"]["LoginWeek"] = json!(1);
    &exact == raw_owner_festival
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_tree_selection_rejects_observed_generation_or_invalid() {
        let raw = json!({
        "Revision":1,"MasterEnabled":false,"Events":[
            {"Id":4182,"Name":"Tree","Enabled":false},
            {"Id":2403,"Name":"Dust","Enabled":false}
        ]})
        .to_string();
        let profile = Profile {
            raw: ActivitySnapshot::parse(&raw).unwrap(),
            live: LiveActivityView {
                schedule: crate::journey_schedule::JourneySchedule::from_shared_json(&raw).unwrap(),
                generation: 1,
                rejected: false,
            },
            kind: Kind::Closed,
        };
        let mut state = State::default();
        state.completed_selection(1, Some(profile.clone()));
        state.observe_profile(Some(&profile));
        assert!(state.pending.is_some());
        let mut changed = profile.clone();
        changed.live.generation += 1;
        assert!(!profile.matches_view(&changed.live));
        state.observe_profile(Some(&changed));
        assert!(state.pending.is_none());
        state.observe_profile(Some(&profile));
        assert!(state.pending.is_none());
        state.completed_selection(1, Some(profile.clone()));
        state.observe_profile(None);
        assert!(state.pending.is_none());
    }

    #[test]
    fn tree_archive_only_exact_previous_first_fact_at_selection() {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type": 1}).to_string(),
            other: Default::default(),
        };
        let now = 1_800_000_000;
        let (today, _) = day_week(now).unwrap();
        let default = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        let first = |day: i32| {
            let mut exact = default.clone();
            exact["Tree"]["Day"] = json!(day);
            exact["Tree"]["Week"] = json!((day - 3) / 7);
            exact["Tree"]["LastLogin"] = json!(day);
            exact["Tree"]["LoginAll"] = json!(1);
            exact["Tree"]["LoginWeek"] = json!(1);
            exact
        };
        for day in [today, today - 1] {
            let book = first(day);
            assert!(exact_prior_first_tree_archive(&row, &book, &book, now));
        }
        let book = first(today);
        assert!(!exact_prior_first_tree_archive(&row, &book, &default, now));
        assert!(!exact_prior_first_tree_archive(
            &row, &default, &default, now
        ));
        let future = first(today + 1);
        assert!(!exact_prior_first_tree_archive(&row, &future, &future, now));
        for (field, value) in [
            ("Week", json!((today - 3) / 7 + 1)),
            ("LastLogin", json!(today - 1)),
            ("LoginAll", json!(2)),
            ("LoginWeek", json!(0)),
            ("WeeklyMask", json!(1)),
            ("Points", json!(1)),
        ] {
            let mut invalid = book.clone();
            invalid["Tree"][field] = value;
            assert!(!exact_prior_first_tree_archive(
                &row, &invalid, &invalid, now
            ));
        }
        for field in [
            "Panda03",
            "Weekly",
            "Journey",
            "LastClassic",
            "FoundSets",
            "Forest",
        ] {
            let mut mixed = book.clone();
            mixed[field] = json!({"unknown": true});
            assert!(!exact_prior_first_tree_archive(&row, &mixed, &mixed, now));
        }
        let mut unrelated = row.clone();
        unrelated.job = 0;
        assert!(!exact_prior_first_tree_archive(
            &unrelated, &book, &book, now
        ));
    }
}
