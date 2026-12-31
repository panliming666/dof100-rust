//! A103/A142 first default Fleet and Ship login bridge.
//! The private caller supplies only actual successful C4 selection and
//! C1715 ready markers. No collect/sail/trade/claim/reward/other admission.
#[path = "game_airship_formation.rs"]
mod formation_proposal;
use formation_proposal::navigation_preview as navigation_delivery;
use formation_proposal::purchase_delivery as trade_delivery;
use formation_proposal::rumor_delivery;
pub(crate) use formation_proposal::{FormationWrite, NavigationWrite, RumorWrite, TradeWrite};

use super::{Services, Session, db};
use crate::{
    activity_control::ActivitySnapshot,
    airship_first_fleet::{self, AIRSHIP_BODY_LEN, FirstFleetScope, FleetLoginFact, FleetPhysical},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::{CharacterRecord, JourneyDocument, StoreError},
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

/// Raw and freshly validated full existing typed live observation.
/// This private integration does not expose a general visibility bit.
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
    let parsed = crate::journey_schedule::JourneySchedule::from_shared_json(&raw).ok()?;
    let raw = ActivitySnapshot::parse(&raw).ok()?;
    let entry = raw.events.iter().find(|e| e.id == 2557)?;
    if parsed != live.schedule
        || raw.revision != live.schedule.revision
        || entry.start_utc.is_some()
        || entry.end_utc.is_some()
        || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
        || raw.events.iter().any(|e| e.enabled && e.id != 2557)
    {
        return None;
    }
    let kind = match (raw.master_enabled, entry.enabled) {
        (false, false) => Kind::Closed,
        (true, true) => Kind::Active,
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
}
#[derive(Clone, PartialEq, Eq)]
struct PriorLogin {
    account: String,
    role: u16,
    day: i32,
    fact: FleetLoginFact,
}
/// Captured after a valid ordinary own roster request but before its C4
/// processing can mint a new Adventure login fact.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct SelectionProfile {
    profile: Profile,
    prior: Option<PriorLogin>,
    trade_exact_selection: bool,
}
struct Selected {
    id: u16,
    captured: SelectionProfile,
    trade_fresh_account: Option<String>,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<Selected>,
    active_verified: Option<OwnerDay>,
    active_seen: bool,
    formation_published: Option<formation_proposal::FormationPublished>,
    formation_ready: Option<formation_proposal::FormationReady>,
    rumor_published: Option<rumor_delivery::RumorPublished>,
    rumor_ready: Option<rumor_delivery::RumorReady>,
    navigation_published: Option<navigation_delivery::NavigationPublished>,
    trade_auth_seen: bool,
    trade_fresh_account: Option<String>,
    trade_pending_sale: Option<trade_delivery::TradePublished>,
    trade_published: Option<trade_delivery::TradePublished>,
}

impl State {
    /// Only successful staged completed C4 or ordinary prepared adoption
    /// can call this. Failed C4 must never erase an existing baseline.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<SelectionProfile>) {
        let trade_auth_seen = self.trade_auth_seen;
        let trade_fresh_account = self.trade_fresh_account.take();
        *self = Self::default();
        self.trade_auth_seen = trade_auth_seen;
        self.pending = captured.map(|captured| Selected {
            id,
            captured,
            trade_fresh_account,
        });
    }
    pub(super) fn observe_trade_frame(&mut self, len: usize) -> io::Result<()> {
        if let Some(trade) = self.trade_published.as_mut() {
            trade.observe_frame(len)?;
        }
        Ok(())
    }
    pub(super) fn tracking(&self) -> bool {
        self.pending.is_some() || self.active_verified.is_some()
    }
    /// Only actual selected actor retirement (C7, disconnect, replacement)
    /// may clear the current selection. No client input invokes it directly.
    pub(super) fn retire(&mut self) {
        let trade_auth_seen = self.trade_auth_seen;
        *self = Self::default();
        self.trade_auth_seen = trade_auth_seen;
    }
    /// First actual successful C1 on this connection only. Repeating C1
    /// after same-connection C7/selection or retirement is not fresh.
    pub(super) fn observe_authenticated_for_trade(&mut self, session: &Session) {
        if self.trade_auth_seen {
            return;
        }
        self.trade_auth_seen = true;
        if !session.rejected
            && !session.channel_reconnect
            && session.selected.is_none()
            && session.verified_mac.is_some()
        {
            self.trade_fresh_account = session.account.clone().filter(|owner| !owner.is_empty());
        }
    }
    /// Invalid actual profile destroys proof; merely reading configuration
    /// must not imitate an observed closed C1715 or cause a new publication.
    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|selected| profile != Some(&selected.captured.profile))
        {
            self.pending = None;
        }
        if self
            .formation_published
            .as_ref()
            .is_some_and(|proof| !proof.matches_observed(profile))
        {
            self.formation_published = None;
        }
        if self
            .formation_ready
            .as_ref()
            .is_some_and(|proof| !proof.matches_observed(profile))
        {
            self.formation_ready = None;
        }
        if self
            .rumor_published
            .as_ref()
            .is_some_and(|p| !p.matches_observed(profile))
        {
            self.rumor_published = None;
        }
        if self
            .rumor_ready
            .as_ref()
            .is_some_and(|p| !p.matches_observed(profile))
        {
            self.rumor_ready = None;
        }
        if self
            .navigation_published
            .as_ref()
            .is_some_and(|proof| !proof.matches_observed_profile(profile))
        {
            self.navigation_published = None;
        }
        if self
            .trade_pending_sale
            .as_ref()
            .is_some_and(|p| !p.matches_observed_profile(profile))
        {
            self.trade_pending_sale = None;
        }
        if self
            .trade_published
            .as_ref()
            .is_some_and(|p| !p.matches_observed_profile(profile))
        {
            self.trade_published = None;
        }
        if profile.is_none() {
            self.retire();
        }
    }
}

fn trusted_seconds(services: &Services) -> io::Result<i64> {
    i64::try_from(services.clock.unix_millis()? / 1000).map_err(|_| db(StoreError::InvalidRecord))
}

fn day(seconds: i64) -> Option<i32> {
    crate::journey::service_day(seconds).ok().filter(|d| *d > 0)
}

/// Capture a real prior ordinary login before C4. The caller must use the
/// actual authenticated owner's valid requested roster row; no selected
/// actor or arbitrary role input can grant the proof.
pub(super) fn capture_selection(
    session: &Session,
    services: &Services,
    target: &CharacterRecord,
    trade_exact_selection: bool,
) -> Option<SelectionProfile> {
    let profile = capture_profile(services)?;
    if session.verified_mac.is_none()
        || session.channel_reconnect
        || session.rejected
        || session.roster.len() != 1
        || session.account.as_deref() != Some(target.account_id.as_str())
        || session
            .roster
            .iter()
            .filter(|row| row.id == target.id && row.account_id == target.account_id)
            .count()
            != 1
        || session.roster_authority.get(&target.id)?.row.account_id != target.account_id
        || session.roster_authority.get(&target.id)?.row.id != target.id
        || target.id == 0
        || target.slot != 0
        || target.level != 1
        || target.job != 2
        || target.state().ok()?.get("grow_type")?.as_u64() != Some(1)
    {
        return None;
    }
    if profile.kind == Kind::Closed {
        return Some(SelectionProfile {
            profile,
            prior: None,
            trade_exact_selection,
        });
    }
    // This read happens before C4. The current C4 itself cannot satisfy it.
    let before = services
        .store
        .first_fleet_owner_snapshot(&target.account_id, target.id)
        .ok()?;
    let physical = before.row();
    // This original fixture has the exact ordinary physical roster row.
    // A transformed runtime inventory needs its own source proof, never
    // a new unbounded world/global lookup from this private activity.
    if physical != target
        || physical.id != target.id
        || physical.account_id != target.account_id
        || &session.roster_authority.get(&target.id)?.row != physical
    {
        return None;
    }
    let today = day(trusted_seconds(services).ok()?)?;
    let fact = airship_first_fleet::prior_login_fact(&before, today)?.clone();
    if capture_profile(services).as_ref() != Some(&profile) {
        return None;
    }
    Some(SelectionProfile {
        profile,
        trade_exact_selection,
        prior: Some(PriorLogin {
            account: target.account_id.clone(),
            role: target.id,
            day: today,
            fact,
        }),
    })
}

/// Genuine current selected owner, source successful C4 vs actual ready.
fn binding(session: &Session, services: &Services, selection: bool) -> Option<OwnerBinding> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || session.channel_reconnect
        || session.rejected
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

fn owner(
    session: &Session,
    services: &Services,
    selection: bool,
) -> Option<(OwnerBinding, FleetPhysical, CharacterRecord)> {
    let identity = binding(session, services, selection)?;
    let cached = session.owner_snapshot.as_ref()?;
    let snapshot = services
        .store
        .first_fleet_owner_snapshot(&identity.account, identity.character)
        .ok()?;
    let physical = snapshot.row();
    if physical.account_id != identity.account
        || physical.id != identity.character
        || cached.characters.as_slice() != std::slice::from_ref(physical)
        || snapshot.revision() < cached.revision
        || super::sole_ordinary_hero_owner(session, services, Some(cached))? != identity
    {
        return None;
    }
    let physical = physical.clone();
    Some((identity, snapshot, physical))
}

fn stable(
    session: &Session,
    services: &Services,
    profile: &Profile,
    identity: &OwnerDay,
    snapshot: &FleetPhysical,
    selection: bool,
) -> io::Result<bool> {
    let Some((fresh_binding, fresh, _)) = owner(session, services, selection) else {
        return Ok(false);
    };
    Ok(fresh_binding == identity.binding
        && &fresh == snapshot
        && capture_profile(services).as_ref() == Some(profile)
        && day(trusted_seconds(services)?) == Some(identity.day))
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

fn send_panel(writer: &mut SharedWriter, body: &[u8; AIRSHIP_BODY_LEN]) -> io::Result<()> {
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2072,
        },
        body,
        false,
    )
}

/// Actual successful selection after real peer binding, never a synthetic
/// owner, direct client action, active pulse, or source-receipt authority.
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
    if selected.captured.profile != initial || initial.kind != Kind::Active {
        return Ok(());
    }
    let Some(prior) = selected.captured.prior.as_ref() else {
        return Ok(());
    };
    state.active_seen = true;
    let Some((binding, snapshot, row)) = owner(session, services, true) else {
        return Ok(());
    };
    if selected.id != row.id || prior.role != row.id || prior.account != row.account_id {
        return Ok(());
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("fleet auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("fleet mail header cache"))?;
    if !headers.is_empty() {
        return Ok(());
    }
    let seconds = trusted_seconds(services)?;
    let Some(today) = day(seconds) else {
        return Ok(());
    };
    let identity = OwnerDay {
        binding,
        day: today,
    };
    if prior.day != today
        || airship_first_fleet::prior_login_fact(&snapshot, today) != Some(&prior.fact)
        || !stable(session, services, &initial, &identity, &snapshot, true)?
    {
        return Ok(());
    }
    let Ok(saved) = services
        .store
        .first_fleet_document(&identity.binding.account, identity.binding.character)
        .or_else(|error| {
            if matches!(error, StoreError::InvalidRecord) {
                services.store.first_cross_fleet_document(
                    &identity.binding.account,
                    identity.binding.character,
                    today,
                    seconds,
                )
            } else {
                Err(error)
            }
        })
    else {
        // Existing actual successful C4 own prior Adventure proof above
        // remains mandatory. Separate exact formed-only same-day read.
        drop(headers);
        drop(shared);
        if rumor_delivery::publish_paid_readonly(
            writer, session, services, &identity, &initial, &selected,
        )? {
            return Ok(());
        }
        if navigation_delivery::publish_battle_won_readonly(
            writer, session, services, &identity, &initial, &selected,
        )? {
            return Ok(());
        }
        if navigation_delivery::publish_returned_readonly(
            writer, session, services, &identity, &initial,
        )? {
            return Ok(());
        }
        // A114 fresh same-day manual departure readback only. No active
        // verification, Added marker or current-session navigation proof.
        if navigation_delivery::manual_transit::publish_manual_transit_readonly(
            writer, session, services, &identity, &initial, &selected,
        )? {
            return Ok(());
        }
        if let Some(formed) =
            formation_proposal::prepare_formed_display(session, services, &identity, &initial, true)
        {
            if let Some(body) = formed.body_before_send(session, services) {
                let body = <&[u8; AIRSHIP_BODY_LEN]>::try_from(body)
                    .map_err(|_| db(StoreError::InvalidRecord))?;
                send_panel(writer, body)?;
                // Read-only existing A103 Added marker, never first-spend
                // authority (the separate initial publication proof is absent).
                state.active_verified = Some(identity);
            }
        } else if navigation_delivery::publish_docked_readonly(
            writer, session, services, &identity, &initial, true,
        )? {
            state.active_verified = Some(identity);
        } else if let Some(publication) = trade_delivery::publish_retained_trade(
            writer,
            session,
            services,
            &identity,
            &initial,
            true,
            selected.captured.trade_exact_selection
                && selected.trade_fresh_account.as_deref()
                    == Some(identity.binding.account.as_str()),
        )? {
            state.active_verified = Some(identity);
            if let trade_delivery::RetainedPublication::BoughtFresh(pending) = publication {
                state.trade_pending_sale = Some(*pending);
            }
        }
        return Ok(());
    };
    if !cache_compatible(&saved, &shared) {
        return Ok(());
    }
    let Ok(Some(scope)) = FirstFleetScope::checked(&snapshot, &row, seconds, None, true, true)
    else {
        return Ok(());
    };
    let cross = saved
        .document
        .as_ref()
        .is_some_and(|raw| airship_first_fleet::exact_cross_document(&row, raw, today, seconds));
    // Native OS entropy is sampled only for a true first source C4. A
    // known same-day durable fleet uses its stored exact sites instead.
    let Ok(Some(plan)) = airship_first_fleet::plan_first_login(&scope, &saved, true) else {
        return Ok(());
    };
    if !stable(session, services, &initial, &identity, &snapshot, true)? {
        return Ok(());
    }
    let confirmed = match plan.write {
        Some(write) => match services.store.commit_first_fleet_current(write) {
            Ok(committed) => {
                // Known commit is durable even if a projection assertion
                // later fails. Adopt actual cache, then suppress if invalid.
                *shared = Some(committed.clone());
                if saved.revision.checked_add(1) != Some(committed.revision)
                    || airship_first_fleet::read_existing(&scope, &committed, true)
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
                // Definite rollback retains exact canonical cache; never
                // publish an uncommitted random outcome or retry this C4.
                return Ok(());
            }
        },
        None => saved,
    };
    let retained = if cross {
        services.store.first_cross_fleet_document(
            &identity.binding.account,
            identity.binding.character,
            today,
            seconds,
        )
    } else {
        services
            .store
            .first_fleet_document(&identity.binding.account, identity.binding.character)
    };
    if !stable(session, services, &initial, &identity, &snapshot, true)?
        || retained.ok().as_ref() != Some(&confirmed)
        || !stable(session, services, &initial, &identity, &snapshot, true)?
    {
        return Ok(());
    }
    drop(headers);
    drop(shared);
    send_panel(writer, &plan.body)?;
    if cross {
        // Initial mixed archive display only; no later fleet action witness.
        return Ok(());
    }
    state.active_verified = Some(identity.clone());
    // Only after the actual successful source initial N2072 output.
    state.formation_published = formation_proposal::capture_actual_publication(
        session, services, state, &initial, &identity, &plan.body,
    );
    state.rumor_published = state
        .formation_published
        .as_ref()
        .map(rumor_delivery::capture_rumor);
    Ok(())
}

/// Actual subsequent C1715 only. A verified active C4 must have already
/// published the canonical same-day first fleet. Closed heartbeat is the
/// observed removal of the private window, not merely a config edit.
/// Reopening reads stored sites only; never initializes, redraws, or adds facts.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    trade_exact_ready: bool,
    actual_auto_ready: bool,
) -> io::Result<()> {
    if state.active_verified.is_none() {
        return Ok(());
    }
    let Some(initial) = capture_profile(services) else {
        state.retire();
        return Ok(());
    };
    state.observe_profile(Some(&initial));
    let Some((binding, snapshot, row)) = owner(session, services, false) else {
        state.retire();
        return Ok(());
    };
    let seconds = trusted_seconds(services)?;
    let Some(today) = day(seconds) else {
        state.retire();
        return Ok(());
    };
    let identity = OwnerDay {
        binding,
        day: today,
    };
    if state.active_verified.as_ref() != Some(&identity)
        || !stable(session, services, &initial, &identity, &snapshot, false)?
    {
        state.retire();
        return Ok(());
    }
    if initial.kind == Kind::Closed {
        state.active_seen = false;
        return Ok(());
    }
    if let Some(published) = state.formation_published.take() {
        // This routine is only invoked after actual C1715 completion,
        // never from a requested action or a configuration observation.
        state.formation_ready =
            formation_proposal::observe_actual_ready(session, services, state, published);
    }
    if actual_auto_ready && let Some(published) = state.rumor_published.take() {
        state.rumor_ready =
            rumor_delivery::observe_rumor_ready(session, services, state, published);
    }
    if trade_exact_ready && let Some(pending) = state.trade_pending_sale.take() {
        state.trade_published =
            trade_delivery::confirm_actual_sale_ready(session, services, state, pending);
    }
    if actual_auto_ready
        && state
            .navigation_published
            .as_ref()
            .is_some_and(|p| p.due(services))
    {
        let Some(published) = state.navigation_published.take() else {
            return Ok(());
        };
        let Some(context) = published.due_context() else {
            return Ok(());
        };
        let Some(opaque) =
            navigation_delivery::seal_due_navigation(session, services, state, published)
        else {
            return Ok(());
        };
        match services.store.commit_navigation_current(opaque) {
            Ok(known) => {
                state.trade_published = None;
                state.trade_pending_sale = None;
                state.navigation_published = navigation_delivery::publish_known_navigation(
                    writer, session, services, state, &context, &known,
                )?;
                return Ok(());
            }
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => return Ok(()),
        }
    }
    if state.active_seen {
        return Ok(());
    }
    // Source Added-only visibility consumes the observation even if the
    // narrowed current image cannot render. No duplicate on repeat.
    state.active_seen = true;
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("fleet auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("fleet mail header cache"))?;
    if !headers.is_empty() || !stable(session, services, &initial, &identity, &snapshot, false)? {
        return Ok(());
    }
    let Ok(saved) = services
        .store
        .first_fleet_document(&identity.binding.account, identity.binding.character)
    else {
        // Same actual observed closed→active C1715 Added path, no second
        // formation creation or action proof. Existing initial flow unchanged.
        drop(headers);
        drop(shared);
        if let Some(formed) = formation_proposal::prepare_formed_display(
            session, services, &identity, &initial, false,
        ) {
            if let Some(body) = formed.body_before_send(session, services) {
                let body = <&[u8; AIRSHIP_BODY_LEN]>::try_from(body)
                    .map_err(|_| db(StoreError::InvalidRecord))?;
                send_panel(writer, body)?;
            }
        } else if !navigation_delivery::publish_docked_readonly(
            writer, session, services, &identity, &initial, false,
        )? {
            trade_delivery::publish_retained_trade(
                writer, session, services, &identity, &initial, false, false,
            )?;
        }
        return Ok(());
    };
    if !cache_compatible(&saved, &shared) {
        return Ok(());
    }
    let Ok(Some(scope)) = FirstFleetScope::checked(&snapshot, &row, seconds, None, true, true)
    else {
        return Ok(());
    };
    let Ok(Some(body)) = airship_first_fleet::read_existing(&scope, &saved, true) else {
        return Ok(());
    };
    if services
        .store
        .first_fleet_document(&identity.binding.account, identity.binding.character)
        .ok()
        .as_ref()
        != Some(&saved)
        || !stable(session, services, &initial, &identity, &snapshot, false)?
    {
        return Ok(());
    }
    send_panel(writer, &body)
}

/// A104 exact four original first formation cases only. No generic
/// airship action/other slot, second valid spend or fresh formed authority.
pub(super) fn try_formation(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !airship_first_fleet::formation::exact_request(request) || state.formation_ready.is_none() {
        return Ok(false);
    }
    let Some(ready) = state.formation_ready.as_ref() else {
        return Ok(false);
    };
    if let Some((panel, ack)) =
        formation_proposal::prepare_refusal(session, services, state, ready, request)
    {
        // Original three exact negative responses: N2072 then Fail19.
        let body = <&[u8; AIRSHIP_BODY_LEN]>::try_from(panel.as_slice())
            .map_err(|_| db(StoreError::InvalidRecord))?;
        send_panel(writer, body)?;
        writer.write_packet(
            MessageKey {
                class: 1,
                opcode: 681,
            },
            &ack,
            false,
        )?;
        return Ok(true);
    }
    let Some(ready) = state.formation_ready.take() else {
        return Ok(false);
    };
    let context = ready.context();
    let Some(opaque) =
        formation_proposal::seal_first_formation(session, services, state, ready, request)
    else {
        return Ok(true);
    };
    match services.store.commit_first_formation_current(opaque) {
        Ok(known) => {
            state.rumor_published = None;
            state.rumor_ready = None;
            if let Some((dock, ack)) = formation_proposal::verify_known_formation(
                session, services, state, &context, &known,
            ) {
                // Actual first formation source order: N2073 then ACK681.
                writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 2073,
                    },
                    &dock,
                    false,
                )?;
                writer.write_packet(
                    MessageKey {
                        class: 1,
                        opcode: 681,
                    },
                    &ack,
                    false,
                )?;
                state.navigation_published =
                    navigation_delivery::observe_actual_formation_publication(
                        session, services, state, &context, &known, &dock, &ack,
                    );
                state.trade_published = trade_delivery::observe_actual_formation_for_purchase(
                    session, services, state, &context, &known, &dock, &ack,
                );
            }
            Ok(true)
        }
        Err(StoreError::CommitOutcomeUnknown) => Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => Ok(true),
    }
}

pub(super) fn navigation_exact_request(request: &[u8]) -> bool {
    navigation_delivery::exact_request(request)
}

/// Three exact source first navigation choices, only from the private
/// successful current-session prior publication. Unknown/replays do not
/// create a new route, write, or blanket refusal.
pub(super) fn try_navigation(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !navigation_exact_request(request)
        || !state
            .navigation_published
            .as_ref()
            .is_some_and(|p| p.accepts(request))
    {
        return Ok(false);
    }
    if let Some(published) = state.navigation_published.as_ref()
        && navigation_delivery::replay_won_battle(
            writer, session, services, state, published, request,
        )?
    {
        return Ok(true);
    }
    let Some(published) = state.navigation_published.take() else {
        return Ok(false);
    };
    let Some(context) = published.context(request) else {
        return Ok(false);
    };
    let Some(opaque) =
        navigation_delivery::seal_navigation(session, services, state, published, request)
    else {
        return Ok(true);
    };
    match services.store.commit_navigation_current(opaque) {
        Ok(known) => {
            state.rumor_published = None;
            state.rumor_ready = None;
            state.trade_published = None;
            state.trade_pending_sale = None;
            state.navigation_published = navigation_delivery::publish_known_navigation(
                writer, session, services, state, &context, &known,
            )?;
            Ok(true)
        }
        Err(StoreError::CommitOutcomeUnknown) => Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => Ok(true),
    }
}

pub(super) fn rumor_exact_request(request: &[u8]) -> bool {
    rumor_delivery::exact_request(request)
}
pub(super) fn try_first_rumor(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !rumor_exact_request(request) || state.rumor_ready.is_none() {
        return Ok(false);
    }
    let Some(ready) = state.rumor_ready.take() else {
        return Ok(false);
    };
    let Some((opaque, context)) =
        rumor_delivery::seal_rumor(session, services, state, ready, request)
    else {
        return Ok(true);
    };
    match services.store.commit_first_rumor_current(opaque) {
        Ok(known) => {
            state.formation_published = None;
            state.formation_ready = None;
            state.navigation_published = None;
            state.trade_pending_sale = None;
            state.trade_published = None;
            state.rumor_published = None;
            rumor_delivery::publish_known_rumor(
                writer, session, services, state, &context, &known,
            )?;
            Ok(true)
        }
        Err(StoreError::CommitOutcomeUnknown) => Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => Ok(true),
    }
}
pub(super) fn trade_exact_request(request: &[u8]) -> bool {
    trade_delivery::trade_request(request)
}

pub(super) fn try_first_trade(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
    unread: impl FnOnce() -> io::Result<i32>,
) -> io::Result<bool> {
    if !trade_exact_request(request)
        || !state
            .trade_published
            .as_ref()
            .is_some_and(|p| p.accepts(request))
    {
        return Ok(false);
    }
    let Some(published) = state.trade_published.take() else {
        return Ok(false);
    };
    if published.sold() {
        return trade_delivery::publish_empty_refusal(
            writer, session, services, state, published, request,
        );
    }
    let context = published.context();
    let Some(opaque) = trade_delivery::seal_trade(session, services, state, published, request)
    else {
        return Ok(true);
    };
    match services.store.commit_first_trade_current(opaque) {
        Ok(known) => {
            state.rumor_published = None;
            state.rumor_ready = None;
            state.navigation_published = None;
            state.trade_published = trade_delivery::publish_known_trade(
                writer, session, services, state, &context, &known, unread,
            )?;
            Ok(true)
        }
        Err(StoreError::CommitOutcomeUnknown) => Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pending_c4_prior_fact_lost_on_real_observed_profile_change() {
        let raw = json!({"Revision":1,"MasterEnabled":true,"Events":[
            {"Id":2557,"Name":"Airship","Enabled":true},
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
            kind: Kind::Active,
        };
        // Synthetic marker purely tests invalidation; never used as live proof.
        let candidate = SelectionProfile {
            profile: profile.clone(),
            trade_exact_selection: false,
            prior: Some(PriorLogin {
                account: "fixture".into(),
                role: 1,
                day: 1,
                fact: FleetLoginFact::from_indexed_store(1, 1, "c".repeat(64)).unwrap(),
            }),
        };
        let mut state = State::default();
        state.completed_selection(1, Some(candidate.clone()));
        assert!(state.tracking());
        state.observe_profile(Some(&profile));
        let mut changed = profile.clone();
        changed.live.generation += 1;
        state.observe_profile(Some(&changed));
        assert!(!state.tracking());
        state.observe_profile(Some(&profile));
        assert!(!state.tracking());
        state.completed_selection(1, Some(candidate));
        state.observe_profile(None);
        assert!(!state.tracking());
    }
    #[test]
    fn trade_fresh_auth_is_consumed_on_selection_and_not_reissued_by_retirement() {
        // Synthetic lifecycle marker only; not live authentication or a
        // document/positive action witness.
        let mut state = State {
            trade_auth_seen: true,
            trade_fresh_account: Some("fixture".to_owned()),
            ..State::default()
        };
        state.completed_selection(1, None);
        assert!(state.trade_auth_seen && state.trade_fresh_account.is_none());
        state.retire();
        assert!(state.trade_auth_seen && state.trade_fresh_account.is_none());
        assert!(state.trade_pending_sale.is_none() && state.trade_published.is_none());
    }
}
