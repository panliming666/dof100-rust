//! Detached A072 actual current-owner private bridge. No registration,
//! generic activity admission, paid draw, attachment claim, or new mailbox
//! authority. Future callers are only successful C4/postbinding, actual
//! C1715 closed/default/used publication, exact class1 C680 slot0 and actual
//! owner departure/retirement under existing command gate.
use super::{Services, Session, db};
use crate::{
    activity_control::ActivitySnapshot,
    jar_free_wood::{self, WoodAction, WoodProfile, WoodScope, WoodState},
    journey_schedule::JourneySchedule,
    online_delivery::{OwnerBinding, SharedWriter},
    store::{JourneyDocument, StoreError, WoodOwnerView},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};
const CONFIG_LIMIT: u64 = 1_048_576;

pub(super) type Profile = WoodProfile;
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected
        || !(live.schedule.jar_shop_default_read_only || live.schedule.jar_shop_default_closed)
    {
        return None;
    }
    let file = File::open(services.activity_file.as_ref()?).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > CONFIG_LIMIT
        || JourneySchedule::from_shared_json(&text).ok()? != live.schedule
    {
        return None;
    }
    let profile = WoodProfile::checked(ActivitySnapshot::parse(&text).ok()?, live.clone())?;
    if services.journey_schedule.refresh().ok()? != live || !profile.matches_view(&live) {
        return None;
    }
    Some(profile)
}
#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    selected: Option<(Identity, Profile)>,
    ready: Option<Identity>,
    wood: WoodState,
}
impl State {
    /// Actual successful staged/ordinary C4 only, exact captured closed
    /// profile. No initial active C4 can mint this proof.
    pub(super) fn completed_selection(&mut self, id: u16, profile: Option<Profile>) {
        self.retire();
        self.pending = profile.filter(|p| !p.is_active()).map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    pub(super) fn tracking(&self) -> bool {
        self.pending.is_some() || self.selected.is_some() || self.ready.is_some()
    }
    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, p)| Some(p) != profile)
        {
            self.pending = None;
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|(_, p)| Some(p) != profile)
        {
            self.selected = None;
        }
        // A valid operator-only close/reopen is not an actual source
        // closed C1715. Retain genuine ready identity, quote still requires
        // its exact profile+generation on positive/free request.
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
        || cached.characters[0] != *row
        || !super::story3147_current_town_owner(session, services).ok()?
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
    identity: &Identity,
    profile: &Profile,
    selection: bool,
) -> bool {
    binding(session, services, selection).as_ref() == Some(&identity.binding)
        && day(services) == Some(identity.day)
        && capture_profile(services).as_ref() == Some(profile)
}
pub(super) fn observe_current_owner(session: &Session, services: &Services, state: &mut State) {
    if let Some(identity) = state.ready.as_ref()
        && (binding(session, services, false).as_ref() != Some(&identity.binding)
            || day(services) != Some(identity.day))
    {
        state.retire();
    }
}
/// Actual successful C4 postbinding only; no store write or projection.
pub(super) fn publish_selection(session: &Session, services: &Services, state: &mut State) {
    let Some((id, captured)) = state.pending.take() else {
        return;
    };
    if captured.is_active() || session.selected.as_ref().map(|r| r.id) != Some(id) {
        return;
    }
    let Some(binding) = binding(session, services, true) else {
        return;
    };
    let Some(day) = day(services) else {
        return;
    };
    let identity = Identity { binding, day };
    if current(session, services, &identity, &captured, true) {
        state.selected = Some((identity, captured));
    }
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
struct Context {
    identity: Identity,
    profile: Profile,
    view: WoodOwnerView,
}
fn read_context(
    session: &Session,
    services: &Services,
    identity: &Identity,
    profile: &Profile,
    shared: &Option<JourneyDocument>,
) -> Option<Context> {
    if !current(session, services, identity, profile, false) {
        return None;
    }
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    // Actual cached current singleton before dedicated RR access.
    if cached.characters.len() != 1 || cached.characters[0] != *row {
        return None;
    }
    let view = services
        .store
        .free_wood_owner_view(&identity.binding.account, identity.binding.character)
        .ok()?;
    if view.physical.row() != row
        || view.physical.revision() < cached.revision
        || !cache_equal(&view.document, shared)
        || !current(session, services, identity, profile, false)
    {
        return None;
    }
    WoodScope::checked(&view.physical, &identity.binding, row, now(services)?).ok()??;
    Some(Context {
        identity: identity.clone(),
        profile: profile.clone(),
        view,
    })
}
fn current_scope<'a>(
    context: &'a Context,
    session: &'a Session,
    services: &Services,
) -> Option<WoodScope<'a>> {
    WoodScope::checked(
        &context.view.physical,
        &context.identity.binding,
        session.selected.as_ref()?,
        now(services)?,
    )
    .ok()?
}
fn stable(
    context: &Context,
    session: &Session,
    services: &Services,
    shared: &Option<JourneyDocument>,
) -> Option<Context> {
    let fresh = read_context(
        session,
        services,
        &context.identity,
        &context.profile,
        shared,
    )?;
    (fresh.view.physical == context.view.physical && fresh.view.document == context.view.document)
        .then_some(fresh)
}
fn write_packets(writer: &mut SharedWriter, packets: &[EntryPacket]) -> io::Result<()> {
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

/// Actual C1715 closed readiness only. First readiness must follow a real
/// successful closed C4; later actual closed heartbeat of the same ready
/// current owner clears the source quote without credit or writes.
pub(super) fn observe_closed_ready(
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    if state.selected.is_none() && state.ready.is_none() {
        state.retire();
        return Ok(());
    }
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return Ok(());
    };
    if profile.is_active() {
        return Ok(());
    }
    let identity = match (&state.ready, state.selected.take()) {
        (Some(ready), _) => ready.clone(),
        (None, Some((selected, captured))) if captured == profile => selected,
        _ => return Ok(()),
    };
    if !current(session, services, &identity, &profile, false) {
        state.retire();
        return Ok(());
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("wood auction read lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("wood mailbox read lock"))?;
    if !headers.is_empty() {
        state.retire();
        return Ok(());
    }
    let Some(context) = read_context(session, services, &identity, &profile, &shared) else {
        return Ok(());
    };
    let Some(scope) = current_scope(&context, session, services) else {
        return Ok(());
    };
    if stable(&context, session, services, &shared).is_some()
        && state
            .wood
            .observe_actual_closed_ready(
                &scope,
                &profile,
                &context.view.document,
                services.clock.as_ref(),
            )
            .unwrap_or(false)
    {
        state.ready = Some(identity);
    } else {
        state.retire();
    }
    Ok(())
}
/// Opaque observation captured before the real A071 default panel write.
/// A mere active heartbeat or cached book can never become draw authority.
pub(super) struct PanelObservation(Context);
pub(super) fn before_default_panel(
    session: &Session,
    services: &Services,
    state: &State,
) -> Option<PanelObservation> {
    let identity = state.ready.as_ref()?;
    let profile = capture_profile(services)?;
    if !profile.is_active() {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let headers = services.pending_mail_headers.lock().ok()?;
    if !headers.is_empty() {
        return None;
    }
    let context = read_context(session, services, identity, &profile, &shared)?;
    let scope = current_scope(&context, session, services)?;
    if state
        .wood
        .pending_panel(
            &scope,
            &profile,
            &context.view.document,
            services.clock.as_ref(),
        )
        .ok()??
        != [0; 28]
    {
        return None;
    }
    Some(PanelObservation(context))
}
/// Only called after existing A071 actual successful N2134 writer.
pub(super) fn after_default_panel(
    state: &mut State,
    observation: Option<PanelObservation>,
    sent: &[u8],
    session: &Session,
    services: &Services,
) {
    let Some(observation) = observation else {
        return;
    };
    if sent != [0; 28] {
        state.retire();
        return;
    }
    let Ok(shared) = services.auction.lock() else {
        state.retire();
        return;
    };
    let Ok(headers) = services.pending_mail_headers.lock() else {
        state.retire();
        return;
    };
    if !headers.is_empty() {
        state.retire();
        return;
    }
    let Some(fresh) = stable(&observation.0, session, services, &shared) else {
        state.retire();
        return;
    };
    let Some(scope) = current_scope(&fresh, session, services) else {
        state.retire();
        return;
    };
    if !state
        .wood
        .observe_actual_panel(
            &scope,
            &fresh.profile,
            &fresh.view.document,
            sent,
            services.clock.as_ref(),
        )
        .unwrap_or(false)
    {
        state.retire();
    }
}
/// Separate exact own used panel after actual closed-ready and active
/// heartbeat. A071 default reader/pending scope remains unmodified.
pub(super) fn publish_used_panel(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    let Some(identity) = state.ready.clone() else {
        return Ok(());
    };
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return Ok(());
    };
    if !profile.is_active() {
        return Ok(());
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("wood used panel auction lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("wood used panel mailbox lock"))?;
    if !headers.is_empty() {
        return Ok(());
    }
    let Some(context) = read_context(session, services, &identity, &profile, &shared) else {
        return Ok(());
    };
    let Some(scope) = current_scope(&context, session, services) else {
        return Ok(());
    };
    let Some(body) = state
        .wood
        .pending_panel(
            &scope,
            &profile,
            &context.view.document,
            services.clock.as_ref(),
        )
        .ok()
        .flatten()
    else {
        return Ok(());
    };
    if body[16] != 1 || stable(&context, session, services, &shared).is_none() {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2134,
        },
        &body,
        false,
    )?;
    let Some(fresh) = stable(&context, session, services, &shared) else {
        state.retire();
        return Ok(());
    };
    let Some(scope) = current_scope(&fresh, session, services) else {
        state.retire();
        return Ok(());
    };
    if !state
        .wood
        .observe_actual_panel(
            &scope,
            &profile,
            &fresh.view.document,
            &body,
            services.clock.as_ref(),
        )
        .unwrap_or(false)
    {
        state.retire();
    }
    Ok(())
}
/// Existing command gate + exact class1 C680 free wood slot0 only. No
/// positive result before actual opaque SQL known commit.
pub(super) fn try_request(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    if !jar_free_wood::exact_request(body) {
        return Ok(false);
    }
    let Some(identity) = state.ready.clone() else {
        return Ok(false);
    };
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return Ok(false);
    };
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("wood auction lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("wood mailbox lock"))?;
    if !headers.is_empty() {
        return Ok(false);
    }
    let Some(context) = read_context(session, services, &identity, &profile, &shared) else {
        return Ok(false);
    };
    let Some(scope) = current_scope(&context, session, services) else {
        return Ok(false);
    };
    let Some(plan) = jar_free_wood::plan(
        &state.wood,
        &scope,
        &profile,
        &context.view.document,
        body,
        services.clock.as_ref(),
    )
    .ok()
    .flatten() else {
        return Ok(false);
    };
    if stable(&context, session, services, &shared).is_none() {
        state.retire();
        return Ok(false);
    }
    match plan {
        WoodAction::Refusal(packets) => {
            if !current(session, services, &identity, &profile, false) {
                return Ok(false);
            }
            write_packets(writer, &packets)?;
            if !profile.is_active() {
                if stable(&context, session, services, &shared).is_some() {
                    state.wood.clear_actual_closed_quote();
                } else {
                    state.retire();
                }
            }
            Ok(true)
        }
        WoodAction::Write(write) => {
            if !profile.is_active() || !current(session, services, &identity, &profile, false) {
                return Ok(false);
            }
            match services.store.commit_free_wood_current(*write) {
                Ok(committed) => {
                    let (document, packets) = committed.into_parts();
                    // Known committed cache adoption is independent of
                    // publication eligibility. Never redraw or retry it.
                    *shared = Some(document.clone());
                    let Some(fresh) = read_context(session, services, &identity, &profile, &shared)
                    else {
                        state.retire();
                        return Ok(true);
                    };
                    if fresh.view.physical != context.view.physical
                        || fresh.view.document != document
                    {
                        state.retire();
                        return Err(db(StoreError::CommitOutcomeUnknown));
                    }
                    let Some(scope) = current_scope(&fresh, session, services) else {
                        state.retire();
                        return Ok(true);
                    };
                    if !current(session, services, &identity, &profile, false) {
                        state.retire();
                        return Ok(true);
                    }
                    write_packets(writer, &packets)?;
                    // Source last click sample is real after this exact
                    // known commit, no earlier than actual positive output.
                    if !state
                        .wood
                        .note_known_commit(&scope, &document, services.clock.as_ref())
                        .unwrap_or(false)
                    {
                        state.retire();
                        return Ok(true);
                    }
                    let Some(last) = packets.last().filter(|p| p.class == 0 && p.opcode == 2134)
                    else {
                        state.retire();
                        return Err(db(StoreError::InvalidRecord));
                    };
                    if stable(&fresh, session, services, &shared).is_none()
                        || !state
                            .wood
                            .observe_actual_panel(
                                &scope,
                                &profile,
                                &document,
                                &last.body,
                                services.clock.as_ref(),
                            )
                            .unwrap_or(false)
                    {
                        state.retire();
                    }
                    Ok(true)
                }
                Err(StoreError::CommitOutcomeUnknown) => {
                    state.retire();
                    Err(db(StoreError::CommitOutcomeUnknown))
                }
                Err(StoreError::Unavailable) => {
                    // Only a definite unchanged fresh current image after
                    // a known precommit failure can yield source refusal.
                    let Some(fresh) = stable(&context, session, services, &shared) else {
                        state.retire();
                        return Ok(true);
                    };
                    let Some(scope) = current_scope(&fresh, session, services) else {
                        state.retire();
                        return Ok(true);
                    };
                    if let Some(packets) = jar_free_wood::rollback_refusal(
                        &state.wood,
                        &scope,
                        &profile,
                        &fresh.view.document,
                        services.clock.as_ref(),
                    )
                    .ok()
                    .flatten()
                    {
                        if current(session, services, &identity, &profile, false) {
                            write_packets(writer, &packets)?;
                        }
                    }
                    Ok(true)
                }
                Err(_) => {
                    state.retire();
                    Ok(true)
                }
            }
        }
    }
}
