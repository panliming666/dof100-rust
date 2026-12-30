//! A046 exact current-owner first natural fruit witness and source delivery.
//! Private actual selected/ready pulse only, no generic activity admission,
//! time injection, source-state import or attachment claim.
//! Callers are actual successful C4 postbinding, genuine closed
//! C1715 readiness, real successfully written active alias N108 and ACK,
//! stable subsequent actual C1715, and actual owner retirement.
//! Initial actual pulse captures dedicated indexed own digest metadata;
//! every minute is a consumed private proposal under actual cache/header
//! guards and only a known durable CAS may advance the timer.
use super::{Services, Session};
use crate::online_delivery::SharedWriter;
use crate::{
    activity_control::ActivitySnapshot,
    fruit_welfare_first::{ExpectedFruitMinute, FruitProfile, FruitTimer},
    journey::service_day,
    journey_schedule::JourneySchedule,
    online_delivery::OwnerBinding,
    store::{CharacterRecord, FruitWelfareRead, JourneyDocument, KnownFruitMinute, StoreError},
};
use dof100_wire::MessageKey;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read},
    sync::MutexGuard,
};
const CONFIG_LIMIT: u64 = 1_048_576;
pub(super) type Profile = FruitProfile;
pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected {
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
    let profile = FruitProfile::checked(ActivitySnapshot::parse(&text).ok()?, live.clone())?;
    if services.journey_schedule.refresh().ok()? != live || !profile.matches_view(&live) {
        return None;
    }
    Some(profile)
}
#[derive(Clone, PartialEq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
    physical: CharacterRecord,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    selected: Option<(Identity, Profile)>,
    ready: Option<Identity>,
    active: Option<Profile>,
    timer: FruitTimer,
    durable: Option<FruitWelfareRead>,
}
impl State {
    /// Actual completed ordinary staged or direct C4 only. A failed C4
    /// must never call this or replace an older real marker.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<Profile>) {
        self.retire();
        self.pending = captured.filter(|p| !p.is_active()).map(|p| (id, p));
    }
    pub(super) fn tracking(&self) -> bool {
        self.pending.is_some()
            || self.selected.is_some()
            || self.ready.is_some()
            || self.active.is_some()
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        if profile.is_none() {
            self.retire();
            return;
        }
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
        if self.active.as_ref().is_some_and(|p| Some(p) != profile) {
            // No catch-up after config/day/owner change; no old sample
            // is carried across a real inactive or changed generation.
            self.active = None;
            self.timer.retire();
            self.durable = None;
        }
    }
}
fn now_day(services: &Services) -> Option<i32> {
    service_day(i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?)
        .ok()
        .filter(|d| *d > 0)
}
fn identity(session: &Session, services: &Services, selection: bool) -> Option<Identity> {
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
                .ok()?
                .ne(row))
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
    Some(Identity {
        binding,
        day: now_day(services)?,
        physical: physical.clone(),
    })
}
fn current(
    session: &Session,
    services: &Services,
    expected: &Identity,
    profile: &Profile,
    selection: bool,
) -> bool {
    identity(session, services, selection).as_ref() == Some(expected)
        && capture_profile(services).as_ref() == Some(profile)
}
/// Future normal existing post-command/idle observer, not a new
/// heartbeat or permission. Any actual owner departure, nonordinary
/// phase/Town change or day change retires continuity immediately, even
/// when no C1715 is sent before a later return to Town.
pub(super) fn observe_current_owner(session: &Session, services: &Services, state: &mut State) {
    if let Some(ready) = state.ready.as_ref()
        && identity(session, services, false).as_ref() != Some(ready)
    {
        state.retire();
    }
}
/// Actual completed successful C4 postbinding only. No SQL lookup for
/// unsupported or wider rosters; existing own physical cache is checked.
pub(super) fn publish_selection(session: &Session, services: &Services, state: &mut State) {
    let Some((id, captured)) = state.pending.take() else {
        return;
    };
    if captured.is_active() || session.selected.as_ref().map(|r| r.id) != Some(id) {
        return;
    }
    let Some(identity) = identity(session, services, true) else {
        return;
    };
    if current(session, services, &identity, &captured, true) {
        state.selected = Some((identity, captured));
    }
}
/// Genuine closed ordinary C1715 ready acknowledgement only, not inferred
/// from a config operator edit. A new selected actor may never reuse it.
pub(super) fn observe_closed_ready(session: &Session, services: &Services, state: &mut State) {
    if state.ready.is_none() && state.selected.is_none() {
        return;
    }
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return;
    };
    if profile.is_active() {
        return;
    }
    if state.active.is_some() {
        state.active = None;
        state.timer.retire();
        state.durable = None;
    }
    let identity = match (&state.ready, state.selected.take()) {
        (Some(ready), _) => ready.clone(),
        (None, Some((selected, captured))) if captured == profile => selected,
        _ => return,
    };
    if current(session, services, &identity, &profile, false) {
        state.ready = Some(identity);
    } else {
        state.retire();
    }
}
fn actual_alias_body() -> Vec<u8> {
    let mut bytes = 5u16.to_le_bytes().to_vec();
    for id in [322u16, 414, 462, 482, 2449] {
        bytes.extend(id.to_le_bytes());
        bytes.push(1);
        bytes.extend([0; 12]);
    }
    bytes.push(0);
    bytes
}
fn cache_compatible(
    saved: &JourneyDocument,
    shared: &Option<JourneyDocument>,
    initial: bool,
) -> bool {
    match shared.as_ref() {
        Some(cache) => {
            cache == saved
                || (initial
                    && saved.revision == 0
                    && saved.document.is_none()
                    && cache.revision == 0
                    && cache.document.as_ref() == Some(&crate::mailbox::default_document()))
        }
        None => initial,
    }
}
/// Actual current endpoint only after genuine C1715 ACK and successful
/// exact isolated active N108 publication. The independently fresh indexed
/// own digest/document is captured here, not supplied by a caller.
pub(super) fn listen_after_actual_active_pulse(
    session: &Session,
    services: &Services,
    state: &mut State,
    actual_request: &[u8],
    actually_written_ack: &[u8],
    actual_uncompressed_n108: &[u8],
    published_profile: &Profile,
) -> io::Result<bool> {
    if state.active.is_some() {
        return Ok(false);
    }
    if actual_request != [0u8; 16]
        || actually_written_ack != [1u8, 0, 0, 0, 0]
        || actual_uncompressed_n108 != actual_alias_body()
    {
        state.retire();
        return Ok(false);
    }
    let Some(identity) = state.ready.clone() else {
        return Ok(false);
    };
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return Ok(false);
    };
    if &profile != published_profile
        || !profile.is_active()
        || !current(session, services, &identity, &profile, false)
    {
        state.retire();
        return Ok(false);
    }
    let shared = match services.auction.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("shared auction cache"));
        }
    };
    let pending = match services.pending_mail_headers.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("mail header cache"));
        }
    };
    if !pending.is_empty() || !current(session, services, &identity, &profile, false) {
        state.retire();
        return Ok(false);
    }
    let Ok(fresh) = services.store.fruit_welfare_first_read(
        &identity.binding.account,
        identity.binding.character,
        identity.day,
    ) else {
        state.retire();
        return Ok(false);
    };
    if session.owner_snapshot.as_ref().map(|s| s.revision) != Some(fresh.world_revision())
        || fresh.row() != &identity.physical
        || !cache_compatible(fresh.document(), &shared, true)
        || !current(session, services, &identity, &profile, false)
    {
        state.retire();
        return Ok(false);
    }
    let valid = match state.timer.begin(
        fresh.row(),
        &identity.binding,
        &profile,
        fresh.document(),
        services.clock.as_ref(),
    ) {
        Ok(valid) => valid,
        Err(error) => {
            state.retire();
            return Err(super::db(error));
        }
    };
    if !valid || !current(session, services, &identity, &profile, false) {
        state.retire();
        return Ok(false);
    }
    state.durable = Some(fresh);
    state.active = Some(profile);
    Ok(true)
}

/// Actual successful heartbeat only. A private ready marker is required
/// for this one isolated original alias; unsupported actors fall through
/// to the unchanged generic activity publisher. The first actual send
/// captures the real timer, not an operator edit or historical timestamp.
pub(super) fn publish_actual_pulse(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
    written_ack: &[u8],
) -> io::Result<bool> {
    if !state.tracking() {
        return Ok(false);
    }
    if request != [0u8; 16] || written_ack != [1u8, 0, 0, 0, 0] {
        state.retire();
        return Ok(false);
    }
    let Some(identity) = state.ready.clone() else {
        return Ok(false);
    };
    let Some(profile) = capture_profile(services) else {
        state.retire();
        return Ok(false);
    };
    if !profile.is_active() {
        return Ok(false);
    }
    if !current(session, services, &identity, &profile, false) {
        state.retire();
        return Ok(false);
    }
    if state.active.is_none() {
        // Preflight actual indexed source-initial owner before the alias.
        // No timer is created until the actual wire send succeeds below.
        {
            let shared = services
                .auction
                .lock()
                .map_err(|_| io::Error::other("shared auction cache"))?;
            let pending = services
                .pending_mail_headers
                .lock()
                .map_err(|_| io::Error::other("mail header cache"))?;
            let Ok(fresh) = services.store.fruit_welfare_first_read(
                &identity.binding.account,
                identity.binding.character,
                identity.day,
            ) else {
                state.retire();
                return Ok(false);
            };
            if !pending.is_empty()
                || session.owner_snapshot.as_ref().map(|s| s.revision)
                    != Some(fresh.world_revision())
                || fresh.row() != &identity.physical
                || !cache_compatible(fresh.document(), &shared, true)
                || !crate::fruit_welfare_first::initial_eligible(
                    fresh.row(),
                    &identity.binding,
                    fresh.document(),
                    services.clock.as_ref(),
                )
                .map_err(super::db)?
                || !current(session, services, &identity, &profile, false)
            {
                state.retire();
                return Ok(false);
            }
        }
        let raw = actual_alias_body();
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw)?;
        let compressed = encoder.finish()?;
        if !session.live_activity.display_changed(&compressed) {
            // An old display is not a new actual first publication.
            state.retire();
            return Ok(false);
        }
        if !current(session, services, &identity, &profile, false) {
            state.retire();
            return Ok(false);
        }
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 108,
            },
            &compressed,
            true,
        )?;
        session.live_activity.display_published(compressed);
        // Already published the genuine source alias; do not immediately
        // replace it with generic display if a fresh validation fails.
        let _ = listen_after_actual_active_pulse(
            session,
            services,
            state,
            request,
            written_ack,
            &raw,
            &profile,
        )?;
        return Ok(true);
    }
    if state.active.as_ref() != Some(&profile) {
        state.retire();
        return Ok(false);
    }
    if state.timer.earned_complete() {
        return Ok(true);
    }
    let Some(opaque) = seal_actual_minute(session, services, state, request, written_ack)? else {
        return Ok(false);
    };
    let known = match services.store.commit_fruit_welfare_current(opaque) {
        Ok(known) => known,
        Err(StoreError::RevisionConflict) => return Ok(false),
        Err(error) => return Err(super::db(error)),
    };
    let Some(known) = known else {
        return Ok(true);
    };
    let Some(packets) = known.current_packets() else {
        return Ok(false);
    };
    if packets.is_empty() {
        return Ok(true);
    }
    // Only the exact known first earned commit can publish; re-read the
    // current own image under the existing ordinary cache/header guards.
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let fresh = services.store.fruit_welfare_first_read(
        &identity.binding.account,
        identity.binding.character,
        identity.day,
    );
    if !pending.is_empty()
        || shared.as_ref() != Some(known.saved().document())
        || fresh.as_ref().ok() != Some(known.saved())
        || state.durable.as_ref() != Some(known.saved())
        || !state.timer.earned_complete()
        || !current(session, services, &identity, &profile, false)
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

/// The sole constructor is an actual subsequent completed heartbeat
/// under the existing command gate; no caller-supplied clock, prior,
/// JSON image, recipient, or entitlement. Own guards are acquired here.
/// A dropped, failed, stale, or uncertain proposal retires continuity.
pub(crate) struct VerifiedFruitMinute<'a> {
    session: &'a Session,
    services: &'a Services,
    state: &'a mut State,
    prior: FruitWelfareRead,
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
    finalized: bool,
}
impl Drop for VerifiedFruitMinute<'_> {
    fn drop(&mut self) {
        if !self.finalized {
            self.state.retire();
        }
    }
}
pub(super) fn seal_actual_minute<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a mut State,
    actual_request: &[u8],
    actually_written_ack: &[u8],
) -> io::Result<Option<VerifiedFruitMinute<'a>>> {
    if state.timer.earned_complete() {
        return Ok(None);
    }
    if actual_request != [0u8; 16] || actually_written_ack != [1u8, 0, 0, 0, 0] {
        state.retire();
        return Ok(None);
    }
    let (Some(identity), Some(profile), Some(prior)) = (
        state.ready.clone(),
        state.active.clone(),
        state.durable.clone(),
    ) else {
        return Ok(None);
    };
    if !state.timer.has_sample() || !current(session, services, &identity, &profile, false) {
        state.retire();
        return Ok(None);
    }
    let shared = match services.auction.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("shared auction cache"));
        }
    };
    let pending = match services.pending_mail_headers.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("mail header cache"));
        }
    };
    if !pending.is_empty()
        || !cache_compatible(prior.document(), &shared, state.timer.is_initial())
        || !current(session, services, &identity, &profile, false)
    {
        state.retire();
        return Ok(None);
    }
    let fresh = match services.store.fruit_welfare_first_read(
        &identity.binding.account,
        identity.binding.character,
        identity.day,
    ) {
        Ok(fresh) => fresh,
        Err(StoreError::RevisionConflict) => {
            state.retire();
            return Ok(None);
        }
        Err(error) => {
            state.retire();
            return Err(super::db(error));
        }
    };
    if fresh != prior
        || fresh.row() != &identity.physical
        || !current(session, services, &identity, &profile, false)
    {
        state.retire();
        return Ok(None);
    }
    Ok(Some(VerifiedFruitMinute {
        session,
        services,
        state,
        prior,
        shared,
        pending,
        finalized: false,
    }))
}

impl VerifiedFruitMinute<'_> {
    pub(crate) fn prior(&self) -> &FruitWelfareRead {
        &self.prior
    }
    pub(crate) fn day(&self) -> Result<i32, StoreError> {
        self.state
            .ready
            .as_ref()
            .map(|i| i.day)
            .ok_or(StoreError::RevisionConflict)
    }
    fn current_prior(&self) -> bool {
        let (Some(identity), Some(profile)) = (&self.state.ready, &self.state.active) else {
            return false;
        };
        self.state.durable.as_ref() == Some(&self.prior)
            && self.state.timer.has_sample()
            && self.pending.is_empty()
            && cache_compatible(
                self.prior.document(),
                &self.shared,
                self.state.timer.is_initial(),
            )
            && current(self.session, self.services, identity, profile, false)
    }
    /// Store calls only after exact fresh world/document/own SQL locks.
    /// Uses actual host wall and monotonic samples, no externally supplied
    /// elapsed value. Early valid pulse returns None without replacing the
    /// sample; invalid timer continuity cannot become a later positive.
    pub(crate) fn locked_expected(
        &mut self,
        locked: &FruitWelfareRead,
    ) -> Result<Option<ExpectedFruitMinute>, StoreError> {
        if locked != &self.prior || !self.current_prior() {
            return Err(StoreError::RevisionConflict);
        }
        let (Some(identity), Some(profile)) = (&self.state.ready, &self.state.active) else {
            return Err(StoreError::RevisionConflict);
        };
        let plan = self.state.timer.plan_minute(
            locked.row(),
            &identity.binding,
            profile,
            locked.document(),
            self.services.clock.as_ref(),
        )?;
        if !self.current_prior() {
            return Err(StoreError::RevisionConflict);
        }
        Ok(plan)
    }
    pub(crate) fn still_current(&self, plan: &ExpectedFruitMinute) -> Result<bool, StoreError> {
        Ok(self.current_prior() && plan.clock_not_before_sample(self.services.clock.as_ref())?)
    }
    /// Explicit no-write completion only when the original sample is
    /// still valid. Known early pulses retain it; errors/invalid scope
    /// leave finalized false and Drop retires the proof.
    pub(crate) fn finish_no_write(&mut self) -> Result<(), StoreError> {
        if !self.current_prior() {
            return Err(StoreError::RevisionConflict);
        }
        self.finalized = true;
        Ok(())
    }
    /// Called only after known SQL commit. Shared cache adopts actual
    /// canonical known image independent of a later current-owner change.
    /// The real in-memory sample advances only if still current and exact;
    /// otherwise retire and suppress any future publication.
    pub(crate) fn finish_known(
        &mut self,
        known: &KnownFruitMinute,
        plan: ExpectedFruitMinute,
    ) -> bool {
        *self.shared = Some(known.saved().document().clone());
        let accepted = (|| {
            let (Some(identity), Some(profile)) = (&self.state.ready, &self.state.active) else {
                return false;
            };
            if !current(self.session, self.services, identity, profile, false)
                || !plan
                    .clock_not_before_sample(self.services.clock.as_ref())
                    .unwrap_or(false)
            {
                return false;
            }
            self.state
                .timer
                .adopt_known(plan, known.saved().document())
                .unwrap_or(false)
        })();
        if accepted {
            self.state.durable = Some(known.saved().clone());
        } else {
            self.state.retire();
        }
        self.finalized = true;
        accepted
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_source_alias_body_not_control_or_extra_event() {
        let body = actual_alias_body();
        assert!(body.len() == 78 && body[..2] == 5u16.to_le_bytes());
        let ids = body[2..77]
            .chunks_exact(15)
            .map(|row| u16::from_le_bytes(row[..2].try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(ids, [322, 414, 462, 482, 2449]);
        assert_eq!(body[77], 0);
    }
}

// Compile-only linkage; no invocation of a clock, SQL, network, owner
// witness, packet publication or timer advancement.
#[cfg(test)]
mod compile_links {
    use super::*;
    use crate::store::NativeMysqlStore;
    #[test]
    fn private_natural_minute_types_link_without_minting_authority() {
        let _ = std::hint::black_box((
            State::completed_selection,
            State::observe_profile,
            observe_current_owner,
            publish_selection,
            observe_closed_ready,
            listen_after_actual_active_pulse,
            seal_actual_minute,
            NativeMysqlStore::commit_fruit_welfare_current,
            KnownFruitMinute::current_packets,
            crate::fruit_welfare_first::exact_first_archive,
        ));
    }
}
