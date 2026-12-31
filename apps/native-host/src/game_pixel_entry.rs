//! Exact narrow source default current-owner Pixel601 entry.
//! No building, sale, trip, claim or reward route.
//! A094 permits only the first natural visitor after actual own entry;
//! later guest-dependent actions remain conservatively blocked.
#[path = "game_pixel_daily_claim.rs"]
pub(crate) mod daily_claim;
#[path = "game_pixel_decoration.rs"]
pub(crate) mod decoration_delivery;
#[path = "game_pixel_default_refusal.rs"]
mod default_refusal_delivery;
#[path = "game_pixel_dispatch.rs"]
pub(crate) mod dispatch_delivery;
pub(crate) use dispatch_delivery::{
    ProductCommitProposal, ProductFingerprint, ProductSqlPrior, TripWrite,
};
#[path = "pixel_market_observed.rs"]
mod first_market;

use super::{Services, Session, db};
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    pixel_entry,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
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
#[derive(Clone, PartialEq, Eq)]
pub(super) struct ExactProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    kind: Kind,
}
pub(super) fn profile(services: &Services) -> io::Result<Option<ExactProfile>> {
    let observed = services.journey_schedule.current();
    if !observed.pixel_isolated_active && !observed.pixel_isolated_closed {
        return Ok(None);
    }
    let Some(path) = services.activity_file.as_ref() else {
        return Ok(None);
    };
    let live = services.journey_schedule.refresh()?;
    if live.rejected {
        return Ok(None);
    }
    // Bound the actual opened file and read from that very handle. A
    // replaced or concurrently extended file cannot bypass the size cap.
    let Ok(file) = File::open(path) else {
        return Ok(None);
    };
    let Ok(metadata) = file.metadata() else {
        return Ok(None);
    };
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return Ok(None);
    }
    let mut raw_json = String::new();
    if file
        .take(CONFIG_LIMIT + 1)
        .read_to_string(&mut raw_json)
        .is_err()
        || raw_json.len() as u64 > CONFIG_LIMIT
    {
        return Ok(None);
    }
    let Ok(raw) = ActivitySnapshot::parse(&raw_json) else {
        return Ok(None);
    };
    // Strict original isolated only601 default-date profile from #584.
    // The shared queue must additionally implement its dedicated owner
    // visibility; this is not a generic activity gate.
    let Some(entry) = raw.events.iter().find(|event| event.id == 601) else {
        return Ok(None);
    };
    if raw.revision != live.schedule.revision
        || entry.start_utc.is_some()
        || entry.end_utc.is_some()
        || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
        || raw.events.iter().any(|e| e.enabled && e.id != 601)
    {
        return Ok(None);
    }
    let kind = match (
        raw.master_enabled,
        entry.enabled,
        live.schedule.pixel_isolated_closed,
        live.schedule.pixel_isolated_active,
    ) {
        (false, false, true, false) => Kind::Closed,
        (true, true, false, true) => Kind::Active,
        _ => return Ok(None),
    };
    if services.journey_schedule.refresh()? != live {
        return Ok(None);
    }
    Ok(Some(ExactProfile { raw, live, kind }))
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}

struct Shown {
    identity: Identity,
    profile: ExactProfile,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, ExactProfile)>,
    closed_selection: Option<(Identity, ExactProfile)>,
    closed_ready: Option<Identity>,
    active_selection: Option<Identity>,
    active_seen: bool,
    shown: Option<Shown>,
    // Source timer starts only on a real committed own entry. A094 permits
    // one natural first visitor while retaining the existing mutation block.
    market: Option<(Identity, i64)>,
    visitor_due_unverified: bool,
    // Source connection clock retains the same actor counter across actual
    // C4/C7 and confirmed closure, not across actual different actor/new socket.
    first_market: first_market::Market,
    market_selection: Option<u16>,
    // Genuine one-use auth marker, preserved only through first completed C4.
    auth_observed: bool,
    fresh_auth: Option<dispatch_delivery::FreshConnection>,
    first_dispatch: Option<dispatch_delivery::FirstEntry>,
    fresh_shown: Option<dispatch_delivery::FreshShown>,
    manual_entry_tick: Option<i64>,
    manual_fresh_auth: bool,
    manual_selection_attempt: bool,
    manual_fresh_selection: bool,
    manual_live: Option<dispatch_delivery::manual_recall_delivery::PublishedLiveTrip>,
    manual_fresh: Option<dispatch_delivery::manual_recall_delivery::FreshTripShown>,
    // Only actual known free placement plus published source N1940/ACK.
    placed_live: Option<dispatch_delivery::free_shop::PlacedLive>,
    product_account:
        Option<dispatch_delivery::free_shop::product_commit::ProductAccountObservation>,
    produced_live: Option<dispatch_delivery::free_shop::product_commit::ProducedLive>,
    // A092/A093 read-only fresh proof is separate from dispatch authority.
    default_refusal: default_refusal_delivery::RefusalState,
    default_refusal_selection: Option<default_refusal_delivery::PendingFresh>,
    decoration: decoration_delivery::DecorationState,
    // Actual one-use first A091 publication, separate from other Pixel paths.
    daily_claim: Option<daily_claim::DailyClaimWitness>,
}
impl State {
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<ExactProfile>) {
        let mut first_market = std::mem::take(&mut self.first_market);
        first_market.clear_confirmed_view();
        let fresh_auth = self.fresh_auth.take();
        let manual_fresh_selection =
            self.manual_fresh_auth && self.manual_selection_attempt && fresh_auth.is_some();
        let auth_observed = self.auth_observed;
        let mut default_refusal = std::mem::take(&mut self.default_refusal);
        let default_refusal_selection = default_refusal.completed_selection();
        let mut decoration = std::mem::take(&mut self.decoration);
        decoration.completed_selection();
        *self = Self::default();
        self.default_refusal = default_refusal;
        self.default_refusal_selection = default_refusal_selection;
        self.first_market = first_market;
        self.auth_observed = auth_observed;
        self.fresh_auth = fresh_auth;
        self.manual_fresh_selection = manual_fresh_selection;
        self.decoration = decoration;
        self.market_selection = Some(id);
        self.pending = captured.map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        // Source UnregisterOnline clears current view but preserves the
        // connection clock's counter. A real new socket initializes default.
        let mut first_market = std::mem::take(&mut self.first_market);
        first_market.clear_confirmed_view();
        let auth_observed = self.auth_observed;
        let mut default_refusal = std::mem::take(&mut self.default_refusal);
        default_refusal.retire();
        let mut decoration = std::mem::take(&mut self.decoration);
        decoration.retire();
        *self = Self::default();
        self.default_refusal = default_refusal;
        self.first_market = first_market;
        self.auth_observed = auth_observed;
        self.decoration = decoration;
    }
    fn observe(&mut self, profile: Option<&ExactProfile>) {
        self.default_refusal.observe_profile(profile);
        self.decoration.observe_profile(profile);
        if self
            .daily_claim
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.daily_claim = None;
        }
        if self
            .placed_live
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.placed_live = None;
        }
        if self
            .product_account
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.product_account = None;
        }
        if self
            .produced_live
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.produced_live = None;
        }
        if profile.is_none() {
            self.default_refusal_selection = None;
        }
        if self
            .first_dispatch
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.first_dispatch = None;
        }
        if self
            .fresh_shown
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.fresh_shown = None;
        }
        if self
            .manual_live
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.manual_live = None;
        }
        if self
            .manual_fresh
            .as_ref()
            .is_some_and(|prior| !prior.matches_observed(profile))
        {
            self.manual_fresh = None;
        }
        if self.first_dispatch.is_none() && self.manual_live.is_none() {
            self.manual_entry_tick = None;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, p)| profile != Some(p))
        {
            self.pending = None;
        }
        if self
            .closed_selection
            .as_ref()
            .is_some_and(|(_, p)| profile != Some(p))
        {
            self.closed_selection = None;
        }
        if self
            .shown
            .as_ref()
            .is_some_and(|s| profile != Some(&s.profile))
        {
            self.shown = None;
        }
        match profile.map(|p| p.kind) {
            // Source clears its market only when a real changed visibility
            // publication is observed in C1715, never a config read alone.
            Some(Kind::Active | Kind::Closed) => {}
            None => {
                self.pending = None;
                self.closed_selection = None;
                self.closed_ready = None;
                self.active_selection = None;
                self.active_seen = true;
                self.shown = None;
                // Rejection/IO cannot establish a source close pulse.
                // Retain any armed obligation and conservatively block it.
                self.visitor_due_unverified |= self.market.is_some();
            }
        }
    }
}
impl ExactProfile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}
pub(super) fn observe_profile(state: &mut State, observed: Option<&ExactProfile>) {
    state.observe(observed);
}

// Actual successful C1 after existing one-use login and ACK. Repeated C1,
// C4 or C7 can never mint a new fresh connection marker.
pub(super) fn observe_authenticated(session: &Session, state: &mut State, manual_exact_auth: bool) {
    if !state.auth_observed {
        state.auth_observed = true;
        state.fresh_auth = dispatch_delivery::capture_new_auth(session);
        state.manual_fresh_auth = manual_exact_auth && state.fresh_auth.is_some();
        state.default_refusal.authenticated(session);
        state.decoration.observe_authenticated(session);
    }
}
pub(super) fn observe_manual_selection_attempt(state: &mut State, exact: bool) {
    state.manual_selection_attempt = exact;
}
pub(super) fn manual_recall_exact_request(body: &[u8]) -> bool {
    dispatch_delivery::manual_recall_delivery::exact_action(body)
}
pub(super) fn try_manual_recall(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    dispatch_delivery::manual_recall_delivery::try_manual_recall(
        writer, session, services, state, body,
    )
}
pub(super) fn apply_dispatch(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
    manual_exact_dispatch: bool,
) -> io::Result<()> {
    dispatch_delivery::apply_dispatch(
        writer,
        session,
        services,
        state,
        request,
        manual_exact_dispatch,
    )
}

pub(super) fn try_decoration(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    let mut decoration = std::mem::take(&mut state.decoration);
    let result =
        decoration_delivery::try_action(writer, session, services, state, &mut decoration, request);
    state.decoration = decoration;
    result
}

pub(super) fn observe_daily_owner(session: &mut Session, services: &Services) {
    daily_claim::observe_current_owner(session, services);
}

pub(super) fn try_daily_claim(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    daily_claim::try_claim(writer, session, services, state, body)
}

pub(super) fn try_free_shop(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    let had_placed = state.placed_live.is_some();
    let mut placed = state.placed_live.take();
    let result = dispatch_delivery::free_shop::apply_free_shop(
        writer,
        session,
        services,
        state,
        &mut placed,
        body,
    );
    state.placed_live = placed;
    // Only a new actual known source placement plus both emitted packets.
    // Duplicate denial or later archive/selection cannot recapture proof.
    if !had_placed && state.placed_live.is_some() && result.as_ref().is_ok_and(|handled| *handled) {
        state.product_account =
            dispatch_delivery::free_shop::product_commit::remember_after_actual_placement(
                session, services, state,
            )
            .ok()
            .flatten();
    } else if state.placed_live.is_none() {
        state.product_account = None;
    }
    result
}

pub(super) fn try_held_product(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    if crate::pixel_free_shop_model::insufficient_product_request(body) {
        return dispatch_delivery::free_shop::product_commit::refuse_insufficient(
            writer, session, services, state, body,
        );
    }
    if !crate::pixel_free_shop_model::product_body_matches(body) {
        return Ok(false);
    }
    let Some(account) = state.product_account.take() else {
        return Ok(false);
    };
    dispatch_delivery::free_shop::product_commit::apply_held_product(
        writer, session, services, state, account, body,
    )
}

pub(super) fn try_boss_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    dispatch_delivery::boss_refusal::try_boss_refusal(writer, session, services, state, body)
}

pub(super) fn try_jar_down_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    dispatch_delivery::jar_down_refusal::try_jar_down_refusal(
        writer, session, services, state, body,
    )
}

pub(super) fn try_gear_point_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    default_refusal_delivery::try_gear_point_refusal(writer, session, services, state, body)
}

pub(super) fn try_default_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    default_refusal_delivery::try_refusal(
        writer,
        session,
        services,
        state,
        &state.default_refusal,
        body,
    )
}

fn now_seconds(services: &Services) -> io::Result<i64> {
    i64::try_from(services.clock.unix_millis()? / 1000).map_err(|_| db(StoreError::InvalidRecord))
}
fn day(seconds: i64) -> io::Result<i32> {
    crate::journey::service_day(seconds).map_err(db)
}

fn owner_binding(
    session: &Session,
    services: &Services,
    selection: bool,
) -> io::Result<Option<OwnerBinding>> {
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
        || room.active_dungeon_route.is_some()
        || room.pending_story_walk.is_some()
        || room.wisdom.is_some()
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || !super::story3147_current_town_owner(session, services)?
    {
        return Ok(None);
    }
    let Some(binding) = super::sole_ordinary_hero_owner(session, services, None) else {
        return Ok(None);
    };
    if services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town presence"))?
        .current_party(&binding)
        .is_some()
    {
        return Ok(None);
    }
    Ok(Some(binding))
}
fn current(
    session: &Session,
    services: &Services,
    initial: &ExactProfile,
    row: &CharacterRecord,
    identity: &Identity,
    selection: bool,
) -> io::Result<bool> {
    Ok(profile(services)?.as_ref() == Some(initial)
        && session.selected.as_ref() == Some(row)
        && owner_binding(session, services, selection)?.as_ref() == Some(&identity.binding)
        && day(now_seconds(services)?)? == identity.day)
}
fn checked_snapshot(
    session: &Session,
    services: &Services,
    row: &CharacterRecord,
    binding: &OwnerBinding,
) -> Result<Option<NativeAccountSnapshot>, StoreError> {
    let snapshot = services.store.pixel_entry_owner_snapshot(&row.account_id)?;
    if snapshot.account.id != row.account_id
        || snapshot.characters.len() != 1
        || snapshot.characters[0].id != row.id
        || super::sole_ordinary_hero_owner(session, services, Some(&snapshot)).as_ref()
            != Some(binding)
    {
        return Ok(None);
    }
    let physical = &snapshot.characters[0];
    if physical != row
        && crate::selection_switch::source_selected_runtime(&snapshot, physical)? != *row
    {
        return Ok(None);
    }
    Ok(Some(snapshot))
}
// The optional read-side Pixel observer is not part of ordinary C4/C1715
// authorization. Check the actual already selected owner's cached physical
// roster before calling the dedicated singleton-only SQL reader. Other
// ordinary roster shapes remain valid, but receive no Pixel projection.
// Never convert this precheck into entry authorization.
fn optional_read_scope(
    cached: Option<&NativeAccountSnapshot>,
    row: &CharacterRecord,
    current_account: &str,
    current_character: u16,
) -> Result<bool, StoreError> {
    let Some(cached) = cached else {
        return Ok(false);
    };
    if cached.account.id != row.account_id
        || current_account != row.account_id
        || current_character != row.id
        || row.id == 0
        || cached.characters.len() != 1
    {
        return Ok(false);
    }
    let physical = &cached.characters[0];
    if physical.id != row.id
        || physical.account_id != row.account_id
        || physical.slot != 0
        || physical.job != 2
        || physical.level != 1
        || physical
            .state()?
            .get("grow_type")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
    {
        return Ok(false);
    }
    Ok(physical == row
        || crate::selection_switch::source_selected_runtime(cached, physical)? == *row)
}

fn optional_read_result<T>(result: Result<Option<T>, StoreError>) -> Result<Option<T>, StoreError> {
    match result {
        // The dedicated read returns this typed error for unsupported
        // singleton scope or a stale physical row. Do not disconnect an
        // otherwise valid ordinary C4/C1715 for an optional absent display.
        Err(StoreError::RevisionConflict) => Ok(None),
        other => other,
    }
}

fn checked_optional_snapshot(
    session: &Session,
    services: &Services,
    row: &CharacterRecord,
    binding: &OwnerBinding,
) -> Result<Option<NativeAccountSnapshot>, StoreError> {
    if !optional_read_scope(
        session.owner_snapshot.as_ref(),
        row,
        &binding.account,
        binding.character,
    )? {
        return Ok(None);
    }
    optional_read_result(checked_snapshot(session, services, row, binding))
}

// A captured actual C4 publication may use dedicated N108 metadata only for
// this exact private ordinary owner scope. This metadata check is not a
// current-ready entry proof; the post-C4 publisher revalidates everything.
pub(super) fn selection_visibility(
    session: &Session,
    services: &Services,
    captured: Option<&ExactProfile>,
    snapshot: &NativeAccountSnapshot,
) -> Option<Vec<u8>> {
    let captured = captured?;
    if captured.kind != Kind::Active
        || profile(services).ok().flatten().as_ref() != Some(captured)
        || session.verified_mac.is_none()
        || session.account.as_deref() != Some(snapshot.account.id.as_str())
        || snapshot.characters.len() != 1
    {
        return None;
    }
    let row = &snapshot.characters[0];
    let selected = session.selected.as_ref()?;
    if row.id != selected.id
        || row.account_id != snapshot.account.id
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()
            .and_then(|state| state.get("grow_type").and_then(serde_json::Value::as_u64))
            != Some(1)
        || (row != selected
            && crate::selection_switch::source_selected_runtime(snapshot, row)
                .ok()
                .as_ref()
                != Some(selected))
    {
        return None;
    }
    let current = services
        .store
        .pixel_entry_owner_snapshot(&row.account_id)
        .ok()?;
    if !same_physical(snapshot, &current)
        || profile(services).ok().flatten().as_ref() != Some(captured)
    {
        return None;
    }
    captured.live.schedule.pixel_visibility().ok()
}
/// Exact source own first/repeated same-day book for normal C4 support
/// clone only; raw whole image checked before any other activity adjustment.
pub(crate) fn exact_current_archive(
    row: &CharacterRecord,
    raw: &serde_json::Value,
    normalized: &serde_json::Value,
    seconds: i64,
) -> bool {
    row.id != 0
        && !row.account_id.is_empty()
        && row.slot == 0
        && row.level == 1
        && row.job == 2
        && row
            .state()
            .ok()
            .and_then(|state| state.get("grow_type").and_then(serde_json::Value::as_u64))
            == Some(1)
        && raw == normalized
        && crate::journey::service_day(seconds)
            .ok()
            .is_some_and(|day| {
                pixel_entry::exact_entered_archive(raw, day)
                    || pixel_entry::dispatch::exact_relogin_archive(raw, day, row.id)
                    || pixel_entry::manual_recall::exact_trip_archive(raw, day, row.id)
                    || pixel_entry::decoration::exact_reselect_image(raw, day)
                    || pixel_entry::free_shop::exact_placed_archive(raw, day)
                    || crate::pixel_free_shop_model::exact_product_archive(raw, day)
            })
}
fn cache_equal(saved: &JourneyDocument, shared: &Option<JourneyDocument>) -> bool {
    shared.as_ref().is_none_or(|cache| {
        cache == saved
            || (saved.revision == 0
                && saved.document.is_none()
                && cache.revision == 0
                && cache.document.as_ref() == Some(&crate::mailbox::default_document()))
    })
}
fn same_physical(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) -> bool {
    a.revision == b.revision
        && a.globals == b.globals
        && a.characters == b.characters
        && a.account.id == b.account.id
        && a.account.created == b.account.created
        && a.account.password_hash == b.account.password_hash
        && a.account.other == b.account.other
}

fn visibility(
    writer: &mut SharedWriter,
    session: &mut Session,
    profile: &ExactProfile,
) -> io::Result<bool> {
    let body = if profile.kind == Kind::Closed {
        crate::live_activity_schedule::visibility_body(&profile.live.schedule)?
    } else {
        profile.live.schedule.pixel_visibility()?
    };
    if session.live_activity.display_changed(&body) {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 108,
            },
            &body,
            true,
        )?;
        session.live_activity.display_published(body);
        return Ok(true);
    }
    Ok(false)
}
fn panel(writer: &mut SharedWriter, body: &[u8]) -> io::Result<()> {
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 1940,
        },
        body,
        false,
    )
}

// Actual successful C4 postbinding only. Separate clock observation from
// activity visibility: a genuine different actor may never enter Pixel.
// Avoid extra reads for unrelated first encounters; unsupported current
// binding leaves the previous counter retained and no active view.
fn observe_market_selection(session: &Session, services: &Services, state: &mut State) {
    let Some(id) = state.market_selection.take() else {
        return;
    };
    if state.pending.is_none() && !state.first_market.has_verified_actor() {
        return;
    }
    let Some(row) = session.selected.as_ref() else {
        return;
    };
    if row.id != id {
        return;
    }
    let Ok(Some(binding)) = owner_binding(session, services, true) else {
        return;
    };
    let Ok(Some(_)) = checked_optional_snapshot(session, services, row, &binding) else {
        return;
    };
    let Ok(day) = now_seconds(services).and_then(day) else {
        return;
    };
    if owner_binding(session, services, true)
        .ok()
        .flatten()
        .as_ref()
        != Some(&binding)
    {
        return;
    }
    state
        .first_market
        .observe_verified_selection(&Identity { binding, day });
}

// Successful C4 source projection happens after real peer binding. Active
// C4 shows read-only exact current canonical state, never mints ready proof.
pub(super) fn publish_selection(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    let actual_completed = state.market_selection.is_some();
    observe_market_selection(session, services, state);
    let manual_fresh_selection =
        actual_completed && std::mem::take(&mut state.manual_fresh_selection);
    let fresh_auth = if actual_completed {
        state.fresh_auth.take()
    } else {
        None
    };
    let default_refusal_fresh = if actual_completed {
        state.default_refusal_selection.take()
    } else {
        None
    };
    let decoration_fresh = if actual_completed {
        state.decoration.take_fresh()
    } else {
        None
    };
    let Some((id, captured)) = state.pending.take() else {
        return Ok(());
    };
    let Some(initial) = profile(services)? else {
        return Ok(());
    };
    if captured != initial {
        return Ok(());
    }
    state.active_seen = initial.kind == Kind::Active;
    let Some(row) = session.selected.clone() else {
        return Ok(());
    };
    if row.id != id {
        return Ok(());
    }
    let Some(binding) = owner_binding(session, services, true)? else {
        return Ok(());
    };
    let Some(snapshot) =
        checked_optional_snapshot(session, services, &row, &binding).map_err(db)?
    else {
        return Ok(());
    };
    let identity = Identity {
        binding,
        day: day(now_seconds(services)?)?,
    };
    if !current(session, services, &initial, &row, &identity, true)? {
        return Ok(());
    }
    if initial.kind == Kind::Closed {
        state.closed_selection = Some((identity, initial));
        return Ok(());
    }
    // A093 fresh exact produced-only V3 is a read-only source display.
    if let Some(fresh) = fresh_auth.as_ref()
        && dispatch_delivery::free_shop::product_commit::publish_fresh_product_view(
            writer,
            session,
            services,
            fresh,
            dispatch_delivery::free_shop::product_commit::FreshProductSelection {
                captured: &initial,
                identity: &identity,
                row: &row,
                snapshot: &snapshot,
            },
        )?
    {
        state.active_selection = Some(identity);
        return Ok(());
    }
    // Source #664 exact placed-only Version2 is only a fresh own read.
    // Consume the genuine first-C4 marker already taken above; this never
    // creates a new ready/entry/dispatch/production or visitor capability.
    if let Some(fresh) = fresh_auth.as_ref()
        && dispatch_delivery::free_shop::publish_fresh_placed_view(
            writer, session, services, fresh, id, &initial,
        )?
    {
        state.active_selection = Some(identity);
        return Ok(());
    }
    // A096 exact fresh repeated-active V3 or retained returned V4 only.
    // Borrow the actual one-use fresh marker before the existing A095 path.
    if manual_fresh_selection && let Some(fresh) = fresh_auth.as_ref() {
        let (handled, shown) = dispatch_delivery::manual_recall_delivery::publish_fresh_trip(
            writer, session, services, state, fresh, id, &initial,
        )?;
        if handled {
            state.active_selection = Some(identity);
            state.manual_fresh = shown;
            return Ok(());
        }
    }
    // Active trip archive can only create next-entry proof from a genuine
    // fresh auth/first C4 read publication. Same-connection reselect never
    // mints this cutoff or new write authority.
    if let Some(fresh_auth) = fresh_auth
        && let Some(shown) = dispatch_delivery::publish_fresh_returned_view(
            writer, session, services, fresh_auth, id, &initial,
        )?
    {
        state.active_selection = Some(identity);
        state.fresh_shown = Some(shown);
        return Ok(());
    }
    if let Some(auth) = decoration_fresh {
        let mut decoration = std::mem::take(&mut state.decoration);
        let result = decoration_delivery::publish_fresh(
            writer,
            session,
            services,
            state,
            &mut decoration,
            auth,
            (id, &initial),
        );
        state.decoration = decoration;
        if result? {
            return Ok(());
        }
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    if !cache_equal(&saved, &shared) {
        return Ok(());
    }
    let body = match pixel_entry::projection(&saved, &row.account_id, identity.day).map_err(db)? {
        Some(body) => body,
        None => {
            // Exact retained returned archive is read-only; no third C4
            // positive mutation authority or generic activity exemption.
            let Some(body) = pixel_entry::dispatch::persisted_return_projection(
                &saved,
                &row.account_id,
                row.id,
                identity.day,
            )
            .map_err(db)?
            else {
                return Ok(());
            };
            body
        }
    };
    if !current(session, services, &initial, &row, &identity, true)? {
        return Ok(());
    }
    let Some(fresh) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(());
    };
    if !same_physical(&snapshot, &fresh) {
        return Ok(());
    }
    visibility(writer, session, &initial)?;
    if !current(session, services, &initial, &row, &identity, true)? {
        return Ok(());
    }
    panel(writer, &body)?;
    // Actual canonical owned N1940 only; optional refusal observation
    // never changes ordinary C4 success or existing Pixel authority.
    if let Some(fresh) = default_refusal_fresh {
        let _ = default_refusal_delivery::remember_fresh_default_view(
            &mut state.default_refusal,
            fresh,
            session,
            services,
            default_refusal_delivery::PublishedDefaultView {
                profile: &initial,
                identity: &identity,
                snapshot: &snapshot,
                document: &saved,
                body: &body,
            },
        );
    }
    state.active_selection = Some(identity);
    Ok(())
}

// Actual C1715 only. Returns true when the dedicated source visibility is
// handled, so the existing generic publisher cannot erase its current list.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
    manual_exact_ready: bool,
) -> io::Result<bool> {
    let Some(initial) = profile(services)? else {
        state.observe(None);
        return Ok(false);
    };
    state.observe(Some(&initial));
    if initial.kind == Kind::Closed
        && state.closed_selection.is_none()
        && !(state.active_seen
            && (state.closed_ready.is_some() || state.active_selection.is_some()))
    {
        return Ok(false);
    }
    if initial.kind == Kind::Active
        && state.closed_ready.is_none()
        && state.active_selection.is_none()
    {
        return Ok(false);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(false);
    };
    let Some(binding) = owner_binding(session, services, false)? else {
        return Ok(false);
    };
    let Some(snapshot) =
        checked_optional_snapshot(session, services, &row, &binding).map_err(db)?
    else {
        return Ok(false);
    };
    let seconds = now_seconds(services)?;
    let identity = Identity {
        binding,
        day: day(seconds)?,
    };
    if !current(session, services, &initial, &row, &identity, false)? {
        return Ok(false);
    }
    if initial.kind == Kind::Closed {
        if state
            .closed_selection
            .as_ref()
            .is_some_and(|(old, p)| old == &identity && p == &initial)
        {
            state.closed_ready = Some(identity.clone());
        }
        state.closed_selection = None;
        let previously_active = state.active_seen
            && (state.closed_ready.as_ref() == Some(&identity)
                || state.active_selection.as_ref() == Some(&identity));
        if previously_active {
            // Only the actual verified closed C1715 changed N108 establishes
            // source ClearPixelView. A close/reopen observed in other commands
            // cannot clear/reset the prior timer obligation.
            if visibility(writer, session, &initial)?
                && current(session, services, &initial, &row, &identity, false)?
            {
                state.active_seen = false;
                state.market = None;
                state.visitor_due_unverified = false;
                state.first_market.clear_confirmed_view();
            }
            return Ok(true);
        }
        return Ok(false);
    }
    state.closed_selection = None;
    let closed = state.closed_ready.as_ref() == Some(&identity);
    let selected = state.active_selection.as_ref() == Some(&identity);
    if !closed && !selected {
        return Ok(false);
    }
    // Actual source due clock blocks later default-only mutations. A094
    // may publish only one genuine first natural visitor from that obligation.
    if state
        .market
        .as_ref()
        .is_some_and(|(owner, due)| owner == &identity && seconds >= *due)
    {
        state.visitor_due_unverified = true;
    }
    if state.active_seen {
        let mut decoration = std::mem::take(&mut state.decoration);
        let result = decoration_delivery::mark_ready(session, services, state, &mut decoration);
        state.decoration = decoration;
        result?;
        // Actual C1715 has now completed real ready. A source fresh C4
        // projection alone never permits next ordinary entry.
        if let Some(shown) = state.fresh_shown.as_mut()
            && !dispatch_delivery::observe_actual_ready(shown, session, services).unwrap_or(false)
        {
            state.fresh_shown = None;
        }
        // Only actual existing C1715-ready can confirm the separate A096
        // fresh V3 read-only projection. Returned4 never becomes ready.
        if let Some(mut shown) = state.manual_fresh.take() {
            if manual_exact_ready && shown.observe_actual_ready(session, services, state) {
                state.manual_fresh = Some(shown);
            }
        }
        // This existing actual C1715 ready path alone may confirm the
        // source-verified fresh read-only default refusal observation.
        let _ = default_refusal_delivery::observe_actual_ready(
            &mut state.default_refusal,
            session,
            services,
            manual_exact_ready,
        );
        if state.visitor_due_unverified {
            let mut market = std::mem::take(&mut state.first_market);
            let result = market.tick_first_actual_ready(writer, session, services, state);
            state.first_market = market;
            let _ = result?;
        }
        return Ok(true);
    }
    state.active_seen = true;
    if state.visitor_due_unverified {
        return Ok(true);
    }
    // A144 exact same-day claimed archive only on actual closed-ready reopen.
    if closed
        && daily_claim::publish_claimed_reopen(
            writer, session, services, state, &initial, &identity,
        )?
    {
        return Ok(true);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(true);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(true);
    };
    if !cache_equal(&saved, &shared) {
        return Ok(true);
    }
    let Some(body) = pixel_entry::projection(&saved, &row.account_id, identity.day).map_err(db)?
    else {
        return Ok(true);
    };
    if !current(session, services, &initial, &row, &identity, false)? {
        return Ok(true);
    }
    let Some(fresh) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(true);
    };
    if !same_physical(&snapshot, &fresh) {
        return Ok(true);
    }
    visibility(writer, session, &initial)?;
    if !current(session, services, &initial, &row, &identity, false)? {
        return Ok(true);
    }
    panel(writer, &body)?;
    if closed {
        state.shown = Some(Shown {
            identity,
            profile: initial,
        });
    }
    Ok(true)
}

/// Opaque actual current-ready game witness, defined at the private game
/// boundary, not mintable from a bool, source receipt, client field or test.
pub(crate) struct VerifiedPixelEntry {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    owner: String,
    role: u16,
    day: i32,
}
impl VerifiedPixelEntry {
    pub(crate) fn snapshot(&self) -> &NativeAccountSnapshot {
        &self.snapshot
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.expected
    }
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }
    pub(crate) fn role(&self) -> u16 {
        self.role
    }
    pub(crate) fn day(&self) -> i32 {
        self.day
    }
}

// Actual success is kept private until rechecking the original owner and
// current profile, physical row and exact returned durable document.
enum EntryOutcome {
    Outside,
    Refused(EntryPacket),
    Silent,
    Committed(Box<CommittedEntry>),
}
struct CommittedEntry {
    identity: Identity,
    profile: ExactProfile,
    snapshot: NativeAccountSnapshot,
    saved: JourneyDocument,
    server_seconds: i64,
    packets: Vec<EntryPacket>,
}

fn commit_current_entry(
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<EntryOutcome> {
    if !pixel_entry::exact_entry_request(body) || state.visitor_due_unverified {
        return Ok(EntryOutcome::Outside);
    }
    let Some(initial) = profile(services)? else {
        return Ok(EntryOutcome::Outside);
    };
    if initial.kind != Kind::Active {
        return Ok(EntryOutcome::Outside);
    }
    let Some(binding) = owner_binding(session, services, false)? else {
        return Ok(EntryOutcome::Outside);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(EntryOutcome::Outside);
    };
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let identity = Identity {
        binding,
        day: day(now_seconds(services)?)?,
    };
    if !pending.is_empty()
        || !state
            .shown
            .as_ref()
            .is_some_and(|s| s.identity == identity && s.profile == initial)
        || state
            .market
            .as_ref()
            .is_some_and(|(old, _)| old != &identity)
        || !current(session, services, &initial, row, &identity, false)?
    {
        return Ok(EntryOutcome::Outside);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(EntryOutcome::Outside);
    };
    if !cache_equal(&saved, &shared) {
        return Ok(EntryOutcome::Outside);
    }
    let Some(snapshot) = checked_snapshot(session, services, row, &identity.binding).map_err(db)?
    else {
        return Ok(EntryOutcome::Outside);
    };
    if !current(session, services, &initial, row, &identity, false)? {
        return Ok(EntryOutcome::Outside);
    }
    let proof = VerifiedPixelEntry {
        snapshot,
        expected: saved,
        owner: row.account_id.clone(),
        role: row.id,
        day: identity.day,
    };
    let Some(plan) = pixel_entry::plan(&proof, body).map_err(db)? else {
        return Ok(EntryOutcome::Outside);
    };
    if !current(session, services, &initial, row, &identity, false)? {
        return Ok(EntryOutcome::Outside);
    }
    let committed = match services.store.commit_pixel_entry_current(plan.write) {
        Ok(committed) => {
            *shared = Some(committed.clone());
            committed
        }
        Err(StoreError::CommitOutcomeUnknown) => return Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => {
            let Ok(fresh) = services.store.load_journey_document() else {
                return Ok(EntryOutcome::Silent);
            };
            let Ok(Some(physical)) = checked_snapshot(session, services, row, &identity.binding)
            else {
                return Ok(EntryOutcome::Silent);
            };
            if fresh != proof.expected
                || !same_physical(&physical, &proof.snapshot)
                || !current(session, services, &initial, row, &identity, false)?
            {
                return Ok(EntryOutcome::Silent);
            }
            return Ok(EntryOutcome::Refused(
                pixel_entry::exact_entry_refusal(body).map_err(db)?,
            ));
        }
    };
    drop(pending);
    drop(shared);
    if !current(session, services, &initial, row, &identity, false)? {
        return Ok(EntryOutcome::Silent);
    }
    let server_seconds = now_seconds(services)?;
    if day(server_seconds)? != identity.day {
        return Ok(EntryOutcome::Silent);
    }
    Ok(EntryOutcome::Committed(Box::new(CommittedEntry {
        identity,
        profile: initial,
        snapshot: proof.snapshot,
        saved: committed,
        server_seconds,
        packets: plan.packets,
    })))
}

// Exact C681 601/[14,1] only. No generic activity/item/visitor operation.
// The real source entry timer is armed after commit, before panel/ACK.
pub(super) fn apply_entry(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
    manual_exact_entry: bool,
) -> io::Result<()> {
    if dispatch_delivery::apply_projected_entry(writer, session, services, state, body)? {
        return Ok(());
    }
    let entry_tick = manual_exact_entry
        .then(|| services.clock.monotonic_millis().ok())
        .flatten()
        .filter(|tick| *tick >= 0);
    let outcome = commit_current_entry(session, services, state, body)?;
    let packets = match outcome {
        EntryOutcome::Silent => return Ok(()),
        EntryOutcome::Outside => vec![pixel_entry::exact_entry_refusal(body).map_err(db)?],
        EntryOutcome::Refused(packet) => vec![packet],
        EntryOutcome::Committed(committed) => {
            let Some(row) = session.selected.as_ref() else {
                return Ok(());
            };
            if !current(
                session,
                services,
                &committed.profile,
                row,
                &committed.identity,
                false,
            )? {
                return Ok(());
            }
            let Some(fresh) = checked_snapshot(session, services, row, &committed.identity.binding)
                .map_err(db)?
            else {
                return Ok(());
            };
            if !same_physical(&fresh, &committed.snapshot)
                || services.store.load_journey_document().ok().as_ref() != Some(&committed.saved)
                || !current(
                    session,
                    services,
                    &committed.profile,
                    row,
                    &committed.identity,
                    false,
                )?
            {
                return Ok(());
            }
            if state.market.is_none() {
                let Some(due) = committed.server_seconds.checked_add(10) else {
                    return Err(db(StoreError::InvalidRecord));
                };
                state.market = Some((committed.identity.clone(), due));
            }
            let mut market = std::mem::take(&mut state.first_market);
            // Additional visitor observation cannot mint a timer or alter the
            // existing A091 success path. On an unavailable recheck, no guest
            // is armed; the original due obligation still conservatively blocks.
            let _ = market.start_after_commit(session, services, state, &committed);
            state.first_market = market;
            // Only after actual successful own N1940 and ACK can the
            // first canonical entry mint the private dispatch observation.
            for packet in &committed.packets {
                writer.write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )?;
            }
            state.first_dispatch = dispatch_delivery::remember_published_first_entry(&committed);
            state.manual_entry_tick = state.first_dispatch.as_ref().and(entry_tick);
            let mut decoration = std::mem::take(&mut state.decoration);
            let result =
                decoration_delivery::remember_published_first(&mut decoration, state, &committed);
            state.decoration = decoration;
            result?;
            // Optional observation cannot change the already completed A091 reply.
            state.daily_claim = daily_claim::remember_after_published_first_entry(
                &committed, session, services, state,
            )
            .ok()
            .flatten();
            return Ok(());
        }
    };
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn observation(enabled: bool, generation: u64) -> ExactProfile {
        let raw_json = json!({"Revision":generation,"MasterEnabled":enabled,"Events":[
            {"Id":601,"Name":"Pixel","Enabled":enabled},{"Id":2403,"Name":"Dust","Enabled":false}
        ]})
        .to_string();
        ExactProfile {
            raw: ActivitySnapshot::parse(&raw_json).unwrap(),
            live: LiveActivityView {
                schedule: crate::journey_schedule::JourneySchedule::from_shared_json(&raw_json)
                    .unwrap(),
                generation,
                rejected: false,
            },
            kind: if enabled { Kind::Active } else { Kind::Closed },
        }
    }
    #[test]
    fn observed_close_reopen_never_clears_unverified_visitor_due() {
        // Pure lifecycle observation, no generated guest, session, clock
        // change, document or actual entry authority.
        let mut state = State {
            active_seen: true,
            visitor_due_unverified: true,
            ..State::default()
        };
        state.observe(Some(&observation(false, 1)));
        assert!(state.active_seen && state.visitor_due_unverified);
        state.observe(Some(&observation(true, 2)));
        assert!(state.active_seen && state.visitor_due_unverified);
        state.observe(None);
        assert!(state.active_seen && state.visitor_due_unverified);
        state.retire();
        assert!(!state.active_seen && !state.visitor_due_unverified);
    }
    #[test]
    fn optional_pixel_projection_requires_current_own_singleton_before_read() {
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic-own".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 1,
            job: 2,
            state_json: serde_json::json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let mut snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: serde_json::json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let owner = row.account_id.as_str();
        assert!(optional_read_scope(Some(&snapshot), &row, owner, row.id).unwrap());
        let mut sibling = row.clone();
        sibling.id = 2;
        sibling.slot = 1;
        snapshot.characters.push(sibling);
        assert!(!optional_read_scope(Some(&snapshot), &row, owner, row.id).unwrap());
        assert!(snapshot.characters.pop().is_some());
        assert!(!optional_read_scope(None, &row, owner, row.id).unwrap());
        assert!(!optional_read_scope(Some(&snapshot), &row, "synthetic-other", row.id).unwrap());
        let mut wrong_role = row.clone();
        wrong_role.id = 2;
        assert!(!optional_read_scope(Some(&snapshot), &wrong_role, owner, row.id).unwrap());
        snapshot.characters[0].level = 2;
        assert!(!optional_read_scope(Some(&snapshot), &row, owner, row.id).unwrap());
    }

    #[test]
    fn optional_pixel_projection_only_read_revision_conflict_is_noop() {
        assert_eq!(optional_read_result(Ok(Some(7))).unwrap(), Some(7));
        assert_eq!(optional_read_result::<u8>(Ok(None)).unwrap(), None);
        assert_eq!(
            optional_read_result::<u8>(Err(StoreError::RevisionConflict)).unwrap(),
            None
        );
        for error in [
            StoreError::Unavailable,
            StoreError::InvalidRecord,
            StoreError::InvalidConfig,
            StoreError::AlreadyInitialized,
            StoreError::CommitOutcomeUnknown,
        ] {
            assert_eq!(optional_read_result::<u8>(Err(error)), Err(error));
        }
    }
}
