//! A040 private actual current-owner natural first HoneyTime bridge.
//! Dedicated typed HoneyProfileKind and only verified source C680 direct shape
//! under the existing command gate.
//! No N108/general activity gate, offline credit, later tier/period, or grant
//! from imported time. Source #600 original natural 30m already verified.
use super::{Services, Session, db};
use crate::{
    activity_control::ActivitySnapshot,
    honey_first_claim::{self, HoneyClock, HoneyProfile, HoneyProfileKind, HoneyScope},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, SharedWriter},
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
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
    kind: HoneyProfileKind,
    active: Option<HoneyProfile>,
}
impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}

pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected || live.schedule.honey_first_profile == HoneyProfileKind::Unsupported {
        return None;
    }
    let path = services.activity_file.as_ref()?;
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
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
    let kind = HoneyProfileKind::from_snapshot(&raw);
    if raw.revision != live.schedule.revision
        || kind != live.schedule.honey_first_profile
        || services.journey_schedule.refresh().ok()? != live
    {
        return None;
    }
    let active = HoneyProfile::checked(&raw, live.generation).ok()?;
    if (kind == HoneyProfileKind::Active) != active.is_some() {
        return None;
    }
    Some(Profile {
        raw,
        live,
        kind,
        active,
    })
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadyKind {
    EarnCurrentSession,
    ClaimedOnly,
    PartialResume,
}
#[derive(Default)]
pub(super) struct State {
    pending: Option<(u16, Profile)>,
    selected: Option<(Identity, Profile)>,
    ready: Option<(Identity, ReadyKind)>,
    observed: Option<Profile>,
    clock: HoneyClock,
}
impl State {
    /// Actual successful staged or ordinary C4 only. Fresh active C4
    /// cannot earn from empty/staged prior; separate claimed-only check
    /// occurs after actual C1715 and fresh current durable owner proof.
    pub(super) fn completed_selection(&mut self, id: u16, captured: Option<Profile>) {
        self.retire();
        self.pending = captured.map(|p| (id, p));
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
    /// Any observed config difference clears the current-time proof. A
    /// legitimate closed→active observation may retain actual ready owner,
    /// but an existing partial nondefault book cannot mint fresh proof.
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
        if self.observed.as_ref() != profile {
            self.clock.clear();
        }
        self.observed = profile.cloned();
        if profile.is_none() {
            self.retire();
        }
    }
}
/// A completed real command that leaves the verified ready owner invalidates
/// the sample, even if the same role later returns to the supported room.
pub(super) fn observe_current_owner(session: &Session, services: &Services, state: &mut State) {
    if let Some((identity, _)) = state.ready.as_ref()
        && (binding(session, services, false).as_ref() != Some(&identity.binding)
            || day(services) != Some(identity.day))
    {
        state.retire();
    }
}

fn day(services: &Services) -> Option<i32> {
    let seconds = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
    crate::journey::service_day(seconds).ok().filter(|d| *d > 0)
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
    profile: &Profile,
    identity: &Identity,
    selection: bool,
) -> bool {
    binding(session, services, selection).as_ref() == Some(&identity.binding)
        && day(services) == Some(identity.day)
        && capture_profile(services).as_ref() == Some(profile)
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
fn own_snapshot(
    session: &Session,
    services: &Services,
    identity: &Identity,
) -> Option<NativeAccountSnapshot> {
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    // Cached exact singleton checked before the dedicated RR reader.
    if cached.characters.len() != 1
        || row.account_id != identity.binding.account
        || row.id != identity.binding.character
    {
        return None;
    }
    let fresh = services
        .store
        .honey_first_owner_snapshot(&row.account_id, row.id)
        .ok()?;
    if fresh.revision < cached.revision
        || fresh.account.id != cached.account.id
        || fresh.characters != cached.characters
        || fresh.account.created != cached.account.created
        || fresh.account.password_hash != cached.account.password_hash
        || fresh.account.other != cached.account.other
        || super::sole_ordinary_hero_owner(session, services, Some(&fresh)).as_ref()
            != Some(&identity.binding)
    {
        return None;
    }
    Some(fresh)
}
fn scope<'a>(
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
) -> Option<HoneyScope<'a>> {
    HoneyScope::checked(snapshot, row, &snapshot.characters, true)
        .ok()
        .flatten()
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
fn current_image(
    session: &Session,
    services: &Services,
    identity: &Identity,
    shared: &Option<JourneyDocument>,
) -> Option<(NativeAccountSnapshot, JourneyDocument)> {
    let before = own_snapshot(session, services, identity)?;
    let saved = services.store.honey_first_document().ok()?;
    cache_equal(&saved, shared).then_some((before, saved))
}
fn unchanged(
    session: &Session,
    services: &Services,
    identity: &Identity,
    before: &NativeAccountSnapshot,
    saved: &JourneyDocument,
) -> bool {
    own_snapshot(session, services, identity).is_some_and(|fresh| same_physical(before, &fresh))
        && services
            .store
            .honey_first_document()
            .is_ok_and(|fresh| fresh == *saved)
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

/// Successful actual C4 postbinding, never publishes/credits anything.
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
        state.selected = Some((identity, captured));
    }
}

/// Actual ready C1715 observation only. Source natural interval can start
/// from a real existing closed-ready owner. An active fresh reauth must
/// independently read a canonical already-claimed first receipt and cannot
/// start an earned proof from an empty/imported prior state.
pub(super) fn observe_ready(
    session: &Session,
    services: &Services,
    state: &mut State,
    exact_ready: bool,
) -> io::Result<()> {
    let Some(initial) = capture_profile(services) else {
        state.retire();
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
    if state
        .selected
        .as_ref()
        .is_some_and(|(old, profile)| old == &identity && profile == &initial)
    {
        let ready_kind = if initial.kind == HoneyProfileKind::Closed {
            Some(ReadyKind::EarnCurrentSession)
        } else {
            (|| {
                let shared = services.auction.lock().ok()?;
                let headers = services.pending_mail_headers.lock().ok()?;
                if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
                    return None;
                }
                let (snapshot, document) = current_image(session, services, &identity, &shared)?;
                let candidate = scope(&snapshot, session.selected.as_ref()?)?;
                let claimed = honey_first_claim::already_claimed(
                    &candidate,
                    &document,
                    services.clock.as_ref(),
                )
                .ok()?;
                if !current(session, services, &initial, &identity, false) {
                    return None;
                }
                if claimed {
                    return Some(ReadyKind::ClaimedOnly);
                }
                // An actual successful fresh C4/ready and exact current
                // canonical unclaimed timer can start only a time segment.
                // The new sample's start is now, not the persisted Through.
                if !exact_ready
                    || !unchanged(session, services, &identity, &snapshot, &document)
                    || !current(session, services, &initial, &identity, false)
                {
                    return None;
                }
                let active = initial.active.as_ref()?;
                if state
                    .clock
                    .begin_partial_resume(&candidate, active, services.clock.as_ref(), &document)
                    .ok()?
                    && current(session, services, &initial, &identity, false)
                    && unchanged(session, services, &identity, &snapshot, &document)
                {
                    Some(ReadyKind::PartialResume)
                } else {
                    state.clock.clear();
                    None
                }
            })()
        };
        state.ready = ready_kind.map(|mode| (identity.clone(), mode));
        state.selected = None;
    }
    if state.ready.as_ref().is_none_or(|(old, _)| old != &identity) {
        state.retire();
        return Ok(());
    }
    // Source periodic sample credit only; no unverified unsolicited pulse
    // response is claimed in this narrow explicit C680 route.
    record_current(session, services, state, false, false)
}

/// Existing already held world/document/owner CAS. The returned document
/// is the actual persisted state, not any elapsed value supplied by a caller.
struct CreditContext<'a> {
    session: &'a Session,
    services: &'a Services,
    initial: &'a Profile,
    identity: &'a Identity,
    before: &'a NativeAccountSnapshot,
    document: &'a JourneyDocument,
    leaving: bool,
    flush: bool,
}

fn credit_locked(
    state: &mut State,
    shared: &mut Option<JourneyDocument>,
    context: CreditContext<'_>,
) -> io::Result<Option<JourneyDocument>> {
    let CreditContext {
        session,
        services,
        initial,
        identity,
        before,
        document,
        leaving,
        flush,
    } = context;
    let Some(active) = initial.active.as_ref() else {
        state.clock.clear();
        return Ok(None);
    };
    let Some(row) = session.selected.as_ref() else {
        state.clock.clear();
        return Ok(None);
    };
    let Some(candidate) = scope(before, row) else {
        state.clock.clear();
        return Ok(None);
    };
    let partial = state
        .ready
        .as_ref()
        .is_some_and(|(_, mode)| *mode == ReadyKind::PartialResume);
    let prepared = if partial {
        state.clock.prepare_partial_credit(
            &candidate,
            active,
            services.clock.as_ref(),
            document,
            leaving,
            flush,
        )
    } else {
        state.clock.prepare_credit(
            &candidate,
            active,
            services.clock.as_ref(),
            document,
            leaving,
            flush,
        )
    };
    let credit = match prepared {
        Ok(Some(credit)) => credit,
        Ok(None) => return Ok(Some(document.clone())),
        Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            // Unsupported/malformed optional read-side scope must never
            // disconnect an unrelated ordinary C1715 or create a proof.
            state.clock.clear();
            return Ok(None);
        }
        Err(error) => return Err(db(error)),
    };
    if !current(session, services, initial, identity, false) {
        state.clock.clear();
        return Ok(None);
    }
    match services.store.commit_honey_credit_current(credit) {
        Ok(committed) => {
            let saved = committed.document().clone();
            *shared = Some(saved.clone());
            if !unchanged(session, services, identity, before, &saved)
                || !current(session, services, initial, identity, false)
            {
                state.clock.clear();
                return Ok(None);
            }
            let accepted = state.clock.accept(committed).map_err(db)?;
            Ok(Some(accepted))
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            state.clock.clear();
            Err(db(StoreError::CommitOutcomeUnknown))
        }
        Err(_) => {
            // Source leaves the previous sample on definite failed save.
            // Only a fresh exact unchanged owner/document can continue.
            if unchanged(session, services, identity, before, document)
                && current(session, services, initial, identity, false)
            {
                Ok(Some(document.clone()))
            } else {
                state.clock.clear();
                Ok(None)
            }
        }
    }
}

/// Current trusted host time only; call at existing post-command/real C1715
/// or pre-retirement boundaries under the unchanged global command gate.
/// Never use a client tick, elapsed request, or an offline duration.
pub(super) fn record_current(
    session: &Session,
    services: &Services,
    state: &mut State,
    leaving: bool,
    flush: bool,
) -> io::Result<()> {
    let Some(initial) = capture_profile(services) else {
        state.retire();
        return Ok(());
    };
    state.observe_profile(Some(&initial));
    if initial.kind != HoneyProfileKind::Active {
        state.clock.clear();
        return Ok(());
    }
    let Some((identity, mode)) = state.ready.clone() else {
        state.clock.clear();
        return Ok(());
    };
    if !matches!(
        mode,
        ReadyKind::EarnCurrentSession | ReadyKind::PartialResume
    ) || !current(session, services, &initial, &identity, false)
    {
        state.clock.clear();
        return Ok(());
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("honey auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("honey pending headers"))?;
    if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
        state.clock.clear();
        return Ok(());
    }
    let Some((before, document)) = current_image(session, services, &identity, &shared) else {
        state.clock.clear();
        return Ok(());
    };
    let _ = credit_locked(
        state,
        &mut shared,
        CreditContext {
            session,
            services,
            initial: &initial,
            identity: &identity,
            before: &before,
            document: &document,
            leaving,
            flush,
        },
    )?;
    if leaving {
        state.retire();
    }
    Ok(())
}

/// Only the exact ordinary current owner active C680 read/first slot (and
/// source higher-slot rejection). Closed/mixed/foreign or wrong request uses
/// the previous unsupported/closed path. No general mail or item mutation.
pub(super) fn try_request(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    if !honey_first_claim::exact_request(body) {
        return Ok(false);
    }
    let Some(initial) = capture_profile(services) else {
        state.retire();
        return Ok(false);
    };
    state.observe_profile(Some(&initial));
    let Some(active) = initial.active.as_ref() else {
        return Ok(false);
    };
    let Some((identity, mode)) = state.ready.clone() else {
        return Ok(false);
    };
    if !current(session, services, &initial, &identity, false) {
        state.retire();
        return Ok(false);
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("honey auction cache"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("honey pending headers"))?;
    if !headers.is_empty() || !current(session, services, &initial, &identity, false) {
        return Ok(true);
    }
    let Some((before, document)) = current_image(session, services, &identity, &shared) else {
        return Ok(true);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(true);
    };
    let Some(candidate) = scope(&before, row) else {
        return Ok(true);
    };
    if mode == ReadyKind::PartialResume && body != [57, 1, 0, 0, 0, 0, 0, 0] {
        return Ok(false);
    }
    let document = if matches!(
        mode,
        ReadyKind::EarnCurrentSession | ReadyKind::PartialResume
    ) {
        let Some(saved) = credit_locked(
            state,
            &mut shared,
            CreditContext {
                session,
                services,
                initial: &initial,
                identity: &identity,
                before: &before,
                document: &document,
                leaving: false,
                flush: true,
            },
        )?
        else {
            return Ok(true);
        };
        saved
    } else {
        if !honey_first_claim::already_claimed(&candidate, &document, services.clock.as_ref())
            .unwrap_or(false)
        {
            state.retire();
            return Ok(true);
        }
        document
    };
    if !current(session, services, &initial, &identity, false)
        || !unchanged(session, services, &identity, &before, &document)
    {
        state.clock.clear();
        return Ok(true);
    }
    if mode == ReadyKind::EarnCurrentSession
        && !honey_first_claim::verified_current_window(
            &candidate,
            active,
            services.clock.as_ref(),
            &document,
            &state.clock,
        )
        .unwrap_or(false)
    {
        // A discarded, closed, imported or exhausted interval has no
        // first-window projection, even for a read or early/higher denial.
        state.clock.clear();
        return Ok(true);
    }
    if mode == ReadyKind::PartialResume
        && !honey_first_claim::verified_partial_window(
            &candidate,
            active,
            services.clock.as_ref(),
            &document,
            &state.clock,
        )
        .unwrap_or(false)
    {
        state.clock.clear();
        return Ok(true);
    }
    let plan = match honey_first_claim::claim(
        &candidate,
        active,
        services.clock.as_ref(),
        &state.clock,
        &document,
        body,
    ) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            state.clock.clear();
            return Ok(true);
        }
        Err(error) => return Err(db(error)),
    };
    let Some(write) = plan.write else {
        let verified_window = match mode {
            ReadyKind::ClaimedOnly => {
                honey_first_claim::already_claimed(&candidate, &document, services.clock.as_ref())
            }
            ReadyKind::PartialResume => honey_first_claim::verified_partial_window(
                &candidate,
                active,
                services.clock.as_ref(),
                &document,
                &state.clock,
            ),
            ReadyKind::EarnCurrentSession => honey_first_claim::verified_current_window(
                &candidate,
                active,
                services.clock.as_ref(),
                &document,
                &state.clock,
            ),
        }
        .unwrap_or(false);
        if verified_window
            && current(session, services, &initial, &identity, false)
            && unchanged(session, services, &identity, &before, &document)
        {
            write_packets(writer, &plan.packets)?;
        }
        return Ok(true);
    };
    // Claimed-only reauth may never create a positive write, even if a
    // later faulty caller somehow passed an earned clock.
    if mode != ReadyKind::EarnCurrentSession {
        state.clock.clear();
        return Ok(true);
    }
    let expected = write.preview_document().map_err(db)?;
    if !current(session, services, &initial, &identity, false)
        || !honey_first_claim::verified_current_window(
            &candidate,
            active,
            services.clock.as_ref(),
            &document,
            &state.clock,
        )
        .unwrap_or(false)
    {
        state.clock.clear();
        return Ok(true);
    }
    match services.store.commit_honey_first_current(write) {
        Ok(committed) => {
            *shared = Some(committed.clone());
            state.clock.clear();
            // A first known successful claim consumes the only timer
            // authority in this scope. Further same-role or fresh owner
            // reads/duplicate refusal remain bounded by the canonical
            // receipt and possible next-tier wall window, no further credit.
            state.ready = Some((identity.clone(), ReadyKind::ClaimedOnly));
            if committed != expected {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            if unchanged(session, services, &identity, &before, &committed)
                && current(session, services, &initial, &identity, false)
            {
                write_packets(writer, &plan.packets)?;
            }
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            state.clock.clear();
            return Err(db(StoreError::CommitOutcomeUnknown));
        }
        Err(_) => {
            if current(session, services, &initial, &identity, false)
                && unchanged(session, services, &identity, &before, &document)
                && honey_first_claim::verified_current_window(
                    &candidate,
                    active,
                    services.clock.as_ref(),
                    &document,
                    &state.clock,
                )
                .unwrap_or(false)
            {
                let packets = honey_first_claim::rollback_reply(
                    &candidate,
                    &document,
                    services.clock.as_ref(),
                )
                .map_err(db)?;
                write_packets(writer, &packets)?;
            } else {
                state.clock.clear();
            }
        }
    }
    Ok(true)
}
