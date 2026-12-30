//! A096 exact source current-owner trip observation and sealed write.
//! Private child of game_pixel_dispatch. Source
//! #603 same-live repeat/recall and #681 genuine interruption recovery.
//! No source state import, general dispatch, battle,
//! visitor, reward or archive-as-action-permission.
use super::*;
use crate::pixel_entry::manual_recall::{self, ExpectedSameLiveAction, SameLiveStage};
use crate::store::{KnownTrip, TripEvidence};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::MutexGuard};

const ASSIGN: [i32; 4] = [601, 13, 10000, 100];

fn evidence(
    session: &Session,
    services: &Services,
    identity: &Identity,
    stage: SameLiveStage,
) -> Option<TripEvidence> {
    services
        .store
        .trip_evidence(
            session.owner_snapshot.as_ref()?,
            &identity.binding.account,
            identity.binding.character,
            identity.day,
            stage,
        )
        .ok()
}

fn source_assignment(request: &[u8]) -> bool {
    request.len() == 16
        && request
            .chunks_exact(4)
            .zip(ASSIGN)
            .all(|(got, value)| got == value.to_le_bytes())
}
fn packet_pair(packets: &[EntryPacket], panel: &[u8], ack: &[u8]) -> bool {
    matches!(packets, [p,a] if p.class==0 && p.opcode==1940 && !p.compressed
        && p.body==panel && a.class==1 && a.opcode==681 && !a.compressed && a.body==ack)
}

struct LiveTrip {
    identity: Identity,
    profile: ExactProfile,
    prior: TripEvidence,
    due: i64,
    observed_tick: i64,
}

/// Existing actual A091 market deadline, never a substituted clock or
/// reset when the current legitimate trip changes. Narrow source
/// before-visitor window and real monotonic bound both required.
fn live_current(session: &Session, services: &Services, state: &State, trip: &LiveTrip) -> bool {
    let Some(row) = session.selected.as_ref() else {
        return false;
    };
    let Ok(now) = now_seconds(services) else {
        return false;
    };
    let Ok(tick) = services.clock.monotonic_millis() else {
        return false;
    };
    !state.visitor_due_unverified
        && state
            .market
            .as_ref()
            .is_some_and(|(identity, due)| identity == &trip.identity && *due == trip.due)
        && trip.profile.kind == Kind::Active
        && trip.due.checked_sub(10).is_some_and(|start| now >= start)
        && trip.due.checked_sub(2).is_some_and(|limit| now < limit)
        && tick
            .checked_sub(trip.observed_tick)
            .is_some_and(|elapsed| (0..8_000).contains(&elapsed))
        && current(session, services, &trip.profile, row, &trip.identity, false).unwrap_or(false)
}

/// Opaque comparison marker only, never a commit capability. A future
/// holder must retire on actual C3/C7/new C4, invalid profile, displaced
/// endpoint, stale day or changed physical image.
pub(in crate::game::pixel_entry_delivery) struct PublishedLiveTrip(LiveTrip);

impl PublishedLiveTrip {
    pub(in crate::game::pixel_entry_delivery) fn matches_observed(
        &self,
        profile: Option<&ExactProfile>,
    ) -> bool {
        profile == Some(&self.0.profile)
    }
}

/// Future caller only after actual A095 known commit AND successful
/// publish_committed true. Uses exact original verified sender profile
/// and identity, exact actual source N1940+ACK, and current typed indexed
/// physical evidence. Never invoke from a request or recovered archive.
pub(super) struct PublishedDispatch<'a, 'w> {
    pub(super) witness: &'a CommitWitness<'w>,
    pub(super) saved: &'a JourneyDocument,
    pub(super) actual_request: &'a [u8],
    pub(super) actually_sent: &'a [EntryPacket],
    pub(super) actual_entry_tick: i64,
}
pub(super) fn observe_actual_first_dispatch(
    session: &Session,
    services: &Services,
    state: &State,
    published: PublishedDispatch<'_, '_>,
) -> Option<PublishedLiveTrip> {
    let PublishedDispatch {
        witness,
        saved,
        actual_request,
        actually_sent,
        actual_entry_tick,
    } = published;
    if !source_assignment(actual_request)
        || witness.expected.revision.checked_add(1) != Some(saved.revision)
    {
        return None;
    }
    let due = witness.dispatch_due?;
    let identity = witness.identity.clone();
    let profile = witness.profile.clone();
    let panel = manual_recall::active_first_body(
        saved,
        &identity.binding.account,
        identity.day,
        identity.binding.character,
    )
    .ok()??;
    let mut ack = [0u8; 45];
    ack[0] = 1;
    ack[1..17].copy_from_slice(actual_request);
    if !packet_pair(actually_sent, &panel, &ack) {
        return None;
    }
    // The actual A091 entry-start monotonic sample must precede the known
    // first dispatch. A dispatch cannot rearm or replace the source clock.
    let tick = services.clock.monotonic_millis().ok()?;
    if actual_entry_tick < 0 || !(0..8_000).contains(&tick.checked_sub(actual_entry_tick)?) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(saved) {
        return None;
    }
    let prior = evidence(session, services, &identity, SameLiveStage::Active2)?;
    if prior.document() != saved {
        return None;
    }
    let trip = LiveTrip {
        identity,
        profile,
        prior,
        due,
        observed_tick: actual_entry_tick,
    };
    if !live_current(session, services, state, &trip)
        || evidence(session, services, &trip.identity, SameLiveStage::Active2).as_ref()
            != Some(&trip.prior)
        || !live_current(session, services, state, &trip)
    {
        return None;
    }
    Some(PublishedLiveTrip(trip))
}

/// Source expected packet comparison only. The expected document stays
/// private, no transport bytes, generic write, or route capability.
pub(super) struct ExpectedTripPackets {
    panel: Option<[u8; 32]>,
    ack: [u8; 32],
}
impl ExpectedTripPackets {
    pub(super) fn matches_packets(&self, panel: Option<&[u8]>, ack: &[u8]) -> bool {
        self.panel == panel.map(|p| <[u8; 32]>::from(Sha256::digest(p)))
            && self.ack == <[u8; 32]>::from(Sha256::digest(ack))
    }
}
fn expected_digests(expected: &ExpectedSameLiveAction) -> ExpectedTripPackets {
    ExpectedTripPackets {
        panel: expected.panel.as_ref().map(|p| Sha256::digest(p).into()),
        ack: Sha256::digest(&expected.ack).into(),
    }
}

pub(super) fn compare_same_live(
    session: &Session,
    services: &Services,
    state: &State,
    published: &PublishedLiveTrip,
    request: &[u8],
) -> Option<ExpectedTripPackets> {
    let trip = &published.0;
    if !live_current(session, services, state, trip) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(trip.prior.document()) {
        return None;
    }
    let fresh = evidence(session, services, &trip.identity, trip.prior.stage())?;
    if fresh != trip.prior {
        return None;
    }
    let expected = manual_recall::expected_same_live_action(
        fresh.document(),
        &trip.identity.binding.account,
        trip.identity.day,
        trip.identity.binding.character,
        request,
    )
    .ok()??;
    if evidence(session, services, &trip.identity, trip.prior.stage()).as_ref() != Some(&fresh)
        || !live_current(session, services, state, trip)
    {
        return None;
    }
    Some(expected_digests(&expected))
}

/// Future known successful same-live repeat or manual recall AND actual
/// successful source publication only. The original real live token is
/// consumed; no archived returned image can create duplicate authority.
/// Does not call a writer or publication.
pub(super) fn observe_actual_same_live_next(
    session: &Session,
    services: &Services,
    state: &State,
    previous: PublishedLiveTrip,
    saved: &JourneyDocument,
    request: &[u8],
    actually_sent: &[EntryPacket],
) -> Option<PublishedLiveTrip> {
    let old = previous.0;
    if !live_current(session, services, state, &old) {
        return None;
    }
    let expected = manual_recall::expected_same_live_action(
        old.prior.document(),
        &old.identity.binding.account,
        old.identity.day,
        old.identity.binding.character,
        request,
    )
    .ok()??;
    let (revision, document) = expected.next_document.as_ref()?;
    if saved.revision != *revision
        || saved.document.as_ref() != Some(document)
        || !packet_pair(actually_sent, expected.panel.as_ref()?, &expected.ack)
    {
        return None;
    }
    let next = match old.prior.stage() {
        SameLiveStage::Active2 => SameLiveStage::Repeated3,
        SameLiveStage::Repeated3 => SameLiveStage::Returned4,
        SameLiveStage::Returned4 => return None,
    };
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(saved) {
        return None;
    }
    let prior = evidence(session, services, &old.identity, next)?;
    if prior.document() != saved
        || !old.prior.same_physical(&prior)
        || evidence(session, services, &old.identity, next).as_ref() != Some(&prior)
        || !live_current(session, services, state, &old)
    {
        return None;
    }
    Some(PublishedLiveTrip(LiveTrip { prior, ..old }))
}

/// Fresh first actual C1/C4 projection plan only; actual visibility and
/// N1940 publication are separate future calls. A returned V4 image is
/// read-only; a repeated active V3 is projected returned but not saved.
pub(super) struct FreshTripPlan {
    identity: Identity,
    profile: ExactProfile,
    prior: TripEvidence,
    panel: Vec<u8>,
}

fn fresh_current(
    session: &Session,
    services: &Services,
    state: &State,
    plan: &FreshTripPlan,
    selection: bool,
) -> bool {
    let Some(row) = session.selected.as_ref() else {
        return false;
    };
    state.market.is_none()
        && !state.visitor_due_unverified
        && plan.profile.kind == Kind::Active
        && current(
            session,
            services,
            &plan.profile,
            row,
            &plan.identity,
            selection,
        )
        .unwrap_or(false)
}

pub(super) fn prepare_fresh_projection(
    session: &Session,
    services: &Services,
    state: &State,
    fresh: &FreshConnection,
    captured_id: u16,
    captured: &ExactProfile,
) -> Option<FreshTripPlan> {
    if fresh.peer != session.peer
        || !Arc::ptr_eq(&fresh.endpoint, &session.endpoint)
        || session.account.as_deref() != Some(fresh.account.as_str())
        || captured.kind != Kind::Active
    {
        return None;
    }
    let row = session.selected.as_ref()?;
    if row.id != captured_id || row.account_id != fresh.account {
        return None;
    }
    let identity = Identity {
        binding: owner_binding(session, services, true).ok()??,
        day: day(now_seconds(services).ok()?).ok()?,
    };
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() {
        return None;
    }
    let prior = evidence(session, services, &identity, SameLiveStage::Repeated3)
        .or_else(|| evidence(session, services, &identity, SameLiveStage::Returned4))?;
    if shared.as_ref() != Some(prior.document()) {
        return None;
    }
    let panel = manual_recall::interrupted_fresh_body(
        prior.document(),
        &identity.binding.account,
        identity.day,
        identity.binding.character,
    )
    .ok()??;
    let plan = FreshTripPlan {
        identity,
        profile: captured.clone(),
        prior,
        panel,
    };
    if !fresh_current(session, services, state, &plan, true)
        || evidence(session, services, &plan.identity, plan.prior.stage()).as_ref()
            != Some(&plan.prior)
        || !fresh_current(session, services, state, &plan, true)
    {
        return None;
    }
    Some(plan)
}

impl FreshTripPlan {
    /// Actual future sender may compare/publish only this source public
    /// projected body, after existing source N108 handling; no save.
    pub(super) fn body_before_send<'a>(
        &'a self,
        session: &Session,
        services: &Services,
        state: &State,
    ) -> Option<&'a [u8]> {
        if evidence(session, services, &self.identity, self.prior.stage()).as_ref()
            != Some(&self.prior)
            || !fresh_current(session, services, state, self, true)
        {
            return None;
        }
        Some(&self.panel)
    }
}

pub(in crate::game::pixel_entry_delivery) struct FreshTripShown {
    projected: FreshTripPlan,
    ready: bool,
}

/// Invoke only after actual successful projected N1940 write from the
/// genuine first C1/C4 plan. Raw repeated active V3 must still be exact.
/// Returned4 may be retained display, never a future action witness.
pub(super) fn observe_actual_fresh_publication(
    session: &Session,
    services: &Services,
    state: &State,
    plan: FreshTripPlan,
    actually_sent: &[u8],
) -> Option<FreshTripShown> {
    if plan.panel != actually_sent || plan.body_before_send(session, services, state).is_none() {
        return None;
    }
    Some(FreshTripShown {
        projected: plan,
        ready: false,
    })
}

impl FreshTripShown {
    /// Actual successful C1715 only. Recheck same current V3 prior, never
    /// qualify read-only V4 or create an earlier source ready marker.
    pub(in crate::game::pixel_entry_delivery) fn observe_actual_ready(
        &mut self,
        session: &Session,
        services: &Services,
        state: &State,
    ) -> bool {
        let p = &self.projected;
        self.ready = (|| {
            let shared = services.auction.lock().ok()?;
            let pending = services.pending_mail_headers.lock().ok()?;
            Some(
                p.prior.stage() == SameLiveStage::Repeated3
                    && pending.is_empty()
                    && shared.as_ref() == Some(p.prior.document())
                    && fresh_current(session, services, state, p, false)
                    && evidence(session, services, &p.identity, p.prior.stage()).as_ref()
                        == Some(&p.prior)
                    && evidence(session, services, &p.identity, p.prior.stage()).as_ref()
                        == Some(&p.prior)
                    && fresh_current(session, services, state, p, false),
            )
        })()
        .unwrap_or(false);
        self.ready
    }
    pub(in crate::game::pixel_entry_delivery) fn matches_observed(
        &self,
        profile: Option<&ExactProfile>,
    ) -> bool {
        profile == Some(&self.projected.profile)
    }
}

pub(super) fn compare_projected_action(
    session: &Session,
    services: &Services,
    state: &State,
    shown: &FreshTripShown,
    request: &[u8],
) -> Option<ExpectedTripPackets> {
    let p = &shown.projected;
    if !shown.ready
        || p.prior.stage() != SameLiveStage::Repeated3
        || !fresh_current(session, services, state, p, false)
    {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(p.prior.document()) {
        return None;
    }
    let fresh = evidence(session, services, &p.identity, p.prior.stage())?;
    if fresh != p.prior {
        return None;
    }
    let expected = manual_recall::expected_interrupted_action(
        fresh.document(),
        &p.identity.binding.account,
        p.identity.day,
        p.identity.binding.character,
        request,
    )
    .ok()??;
    if evidence(session, services, &p.identity, p.prior.stage()).as_ref() != Some(&fresh)
        || !fresh_current(session, services, state, p, false)
    {
        return None;
    }
    Some(expected_digests(&expected))
}

/// The future actual request handler takes a one-use marker out of private
/// State before calling. The write seal borrows that exact marker with
/// real auction/header guards; no raw request or archive can create one.
#[derive(Clone, Copy)]
enum WriteOrigin<'a> {
    Live(&'a PublishedLiveTrip),
    Fresh(&'a FreshTripShown),
}

pub(crate) struct TripWrite<'a> {
    origin: WriteOrigin<'a>,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    request: Vec<u8>,
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}
impl TripWrite<'_> {
    pub(crate) fn prior(&self) -> &TripEvidence {
        match self.origin {
            WriteOrigin::Live(t) => &t.0.prior,
            WriteOrigin::Fresh(t) => &t.projected.prior,
        }
    }
    pub(crate) fn projected(&self) -> bool {
        matches!(self.origin, WriteOrigin::Fresh(_))
    }
    pub(crate) fn request(&self) -> &[u8] {
        &self.request
    }
    pub(crate) fn still_current(&self) -> bool {
        self.pending.is_empty()
            && self.shared.as_ref() == Some(self.prior().document())
            && match self.origin {
                WriteOrigin::Live(t) => live_current(self.session, self.services, self.state, &t.0),
                WriteOrigin::Fresh(t) => {
                    t.ready
                        && t.projected.prior.stage() == SameLiveStage::Repeated3
                        && fresh_current(
                            self.session,
                            self.services,
                            self.state,
                            &t.projected,
                            false,
                        )
                }
            }
    }
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownTrip) {
        *self.shared = Some(known.saved().clone());
    }
}

fn seal_write<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    origin: WriteOrigin<'a>,
    request: &[u8],
) -> Option<TripWrite<'a>> {
    if !matches!(request.len(), 12 | 16) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    let sealed = TripWrite {
        origin,
        session,
        services,
        state,
        request: request.to_vec(),
        shared,
        pending,
    };
    if !sealed.still_current() {
        return None;
    }
    let prior = sealed.prior();
    let identity = match sealed.origin {
        WriteOrigin::Live(t) => &t.0.identity,
        WriteOrigin::Fresh(t) => &t.projected.identity,
    };
    let fresh = evidence(session, services, identity, prior.stage())?;
    if &fresh != prior {
        return None;
    }
    let outcome = if sealed.projected() {
        manual_recall::expected_interrupted_action(
            fresh.document(),
            &identity.binding.account,
            identity.day,
            identity.binding.character,
            request,
        )
    } else {
        manual_recall::expected_same_live_action(
            fresh.document(),
            &identity.binding.account,
            identity.day,
            identity.binding.character,
            request,
        )
    }
    .ok()??;
    if outcome.next_document.is_none()
        || outcome.panel.is_none()
        || evidence(session, services, identity, prior.stage()).as_ref() != Some(&fresh)
        || !sealed.still_current()
    {
        return None;
    }
    Some(sealed)
}
pub(super) fn seal_live<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    marker: &'a PublishedLiveTrip,
    request: &[u8],
) -> Option<TripWrite<'a>> {
    seal_write(session, services, state, WriteOrigin::Live(marker), request)
}
pub(super) fn seal_fresh<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    marker: &'a FreshTripShown,
    request: &[u8],
) -> Option<TripWrite<'a>> {
    seal_write(
        session,
        services,
        state,
        WriteOrigin::Fresh(marker),
        request,
    )
}

/// Fixed source action choices only. The actual request dispatcher
/// separately checks class1/opcode681 and holds the original command gate.
pub(in crate::game::pixel_entry_delivery) fn exact_action(request: &[u8]) -> bool {
    source_assignment(request)
        || recall_request(request)
        || pixel_entry::exact_entry_request(request)
}
fn recall_request(body: &[u8]) -> bool {
    body.len() == 16
        && body
            .chunks_exact(4)
            .zip([601i32, 13, 10000, 0])
            .all(|(got, v)| got == v.to_le_bytes())
}

pub(in crate::game::pixel_entry_delivery) fn publish_fresh_trip(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &State,
    fresh: &FreshConnection,
    id: u16,
    profile: &ExactProfile,
) -> io::Result<(bool, Option<FreshTripShown>)> {
    let Some(plan) = prepare_fresh_projection(session, services, state, fresh, id, profile) else {
        return Ok((false, None));
    };
    let Ok(shared) = services.auction.lock() else {
        return Ok((false, None));
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok((false, None));
    };
    if !pending.is_empty()
        || shared.as_ref() != Some(plan.prior.document())
        || plan.body_before_send(session, services, state).is_none()
    {
        return Ok((false, None));
    }
    visibility(writer, session, profile)?;
    let Some(body) = plan.body_before_send(session, services, state) else {
        return Ok((true, None));
    };
    let body = body.to_vec();
    panel(writer, &body)?;
    Ok((
        true,
        observe_actual_fresh_publication(session, services, state, plan, &body),
    ))
}

/// Source packets are sent only for a known commit, after the same exact
/// current owner/profile and double indexed post-image comparison under
/// cache/header locks. No archive may mint a same-live marker.
fn send_known(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    origin: WriteOrigin<'_>,
    known: &KnownTrip,
) -> io::Result<Option<Vec<EntryPacket>>> {
    let (identity, current) = match origin {
        WriteOrigin::Live(t) => (&t.0.identity, live_current(session, services, state, &t.0)),
        WriteOrigin::Fresh(t) => (
            &t.projected.identity,
            t.ready && fresh_current(session, services, state, &t.projected, false),
        ),
    };
    if !current {
        return Ok(None);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(None);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(None);
    };
    if !pending.is_empty() || shared.as_ref() != Some(known.saved()) {
        return Ok(None);
    }
    let Some(current_read) = evidence(session, services, identity, known.stage()) else {
        return Ok(None);
    };
    if !known.matches_current(&current_read)
        || evidence(session, services, identity, known.stage()).as_ref() != Some(&current_read)
        || !match origin {
            WriteOrigin::Live(t) => live_current(session, services, state, &t.0),
            WriteOrigin::Fresh(t) => {
                t.ready && fresh_current(session, services, state, &t.projected, false)
            }
        }
    {
        return Ok(None);
    }
    let (panel, ack) = known.packets();
    let packets = vec![
        EntryPacket {
            class: 0,
            opcode: 1940,
            body: panel.to_vec(),
            compressed: false,
        },
        EntryPacket {
            class: 1,
            opcode: 681,
            body: ack.to_vec(),
            compressed: false,
        },
    ];
    for packet in &packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            false,
        )?;
    }
    Ok(Some(packets))
}

fn emit_exact_denial(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    origin: WriteOrigin<'_>,
    expected: &ExpectedSameLiveAction,
    digests: &ExpectedTripPackets,
) -> io::Result<bool> {
    if expected.next_document.is_some()
        || expected.panel.is_some()
        || !digests.matches_packets(None, &expected.ack)
    {
        return Ok(false);
    }
    let (identity, prior, current) = match origin {
        WriteOrigin::Live(t) => (
            &t.0.identity,
            &t.0.prior,
            live_current(session, services, state, &t.0),
        ),
        WriteOrigin::Fresh(t) => (
            &t.projected.identity,
            &t.projected.prior,
            t.ready && fresh_current(session, services, state, &t.projected, false),
        ),
    };
    if !current {
        return Ok(false);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(false);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(false);
    };
    if !pending.is_empty()
        || shared.as_ref() != Some(prior.document())
        || evidence(session, services, identity, prior.stage()).as_ref() != Some(prior)
        || evidence(session, services, identity, prior.stage()).as_ref() != Some(prior)
        || !match origin {
            WriteOrigin::Live(t) => live_current(session, services, state, &t.0),
            WriteOrigin::Fresh(t) => {
                t.ready && fresh_current(session, services, state, &t.projected, false)
            }
        }
    {
        return Ok(false);
    }
    writer.write_packet(
        MessageKey {
            class: 1,
            opcode: 681,
        },
        &expected.ack,
        false,
    )?;
    Ok(true)
}

/// Caller retains original command gate. Only the exact source marker
/// held by this real session can advance one stage. Other routes fall
/// through unchanged; a failed or unknown positive never remints a token.
pub(in crate::game::pixel_entry_delivery) fn try_manual_recall(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    if !exact_action(request) {
        return Ok(false);
    }
    if let Some(marker) = state.manual_live.take() {
        let prior = &marker.0.prior;
        let identity = &marker.0.identity;
        let expected = manual_recall::expected_same_live_action(
            prior.document(),
            &identity.binding.account,
            identity.day,
            identity.binding.character,
            request,
        )
        .map_err(db)?;
        let Some(expected) = expected else {
            // Only the already source-verified cases are handled here.
            state.manual_live = Some(marker);
            return Ok(false);
        };
        if expected.next_document.is_none() {
            let Some(digests) = compare_same_live(session, services, state, &marker, request)
            else {
                return Ok(false);
            };
            if !live_current(session, services, state, &marker.0) {
                return Ok(false);
            }
            let handled = emit_exact_denial(
                writer,
                session,
                services,
                state,
                WriteOrigin::Live(&marker),
                &expected,
                &digests,
            )?;
            if handled {
                state.manual_live = Some(marker);
            }
            return Ok(handled);
        }
        let Some(sealed) = seal_live(session, services, state, &marker, request) else {
            return Ok(false);
        };
        let known = match services.store.commit_trip_current(sealed) {
            Ok(value) => value,
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => return Ok(true),
        };
        if let Some(sent) = send_known(
            writer,
            session,
            services,
            state,
            WriteOrigin::Live(&marker),
            &known,
        )? {
            state.manual_live = observe_actual_same_live_next(
                session,
                services,
                state,
                marker,
                known.saved(),
                request,
                &sent,
            );
        }
        return Ok(true);
    }
    if let Some(shown) = state.manual_fresh.take() {
        let p = &shown.projected;
        let expected = manual_recall::expected_interrupted_action(
            p.prior.document(),
            &p.identity.binding.account,
            p.identity.day,
            p.identity.binding.character,
            request,
        )
        .map_err(db)?;
        let Some(expected) = expected else {
            state.manual_fresh = Some(shown);
            return Ok(false);
        };
        if !shown.ready {
            state.manual_fresh = Some(shown);
            return Ok(false);
        }
        if expected.next_document.is_none() {
            let Some(digests) = compare_projected_action(session, services, state, &shown, request)
            else {
                return Ok(false);
            };
            if !fresh_current(session, services, state, &shown.projected, false) {
                return Ok(false);
            }
            let handled = emit_exact_denial(
                writer,
                session,
                services,
                state,
                WriteOrigin::Fresh(&shown),
                &expected,
                &digests,
            )?;
            if handled {
                state.manual_fresh = Some(shown);
            }
            return Ok(handled);
        }
        let Some(sealed) = seal_fresh(session, services, state, &shown, request) else {
            return Ok(false);
        };
        let known = match services.store.commit_trip_current(sealed) {
            Ok(value) => value,
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => return Ok(true),
        };
        let seconds = now_seconds(services)?;
        let identity = shown.projected.identity.clone();
        if day(seconds)? != identity.day {
            return Ok(true);
        }
        let due = seconds
            .checked_add(10)
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        let _ = send_known(
            writer,
            session,
            services,
            state,
            WriteOrigin::Fresh(&shown),
            &known,
        )?;
        // Same existing source fresh-entry due obligation. This retained
        // nonempty returned roster must not arm the first visitor marker.
        state.market = Some((identity, due));
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod compile_links {
    use super::*;
    use crate::store::NativeMysqlStore;

    #[test]
    fn private_recall_types_link_without_minting_authority() {
        let _ = std::hint::black_box((
            observe_actual_first_dispatch,
            compare_same_live,
            observe_actual_same_live_next,
            prepare_fresh_projection,
            observe_actual_fresh_publication,
            compare_projected_action,
            PublishedLiveTrip::matches_observed,
            FreshTripShown::matches_observed,
            FreshTripShown::observe_actual_ready,
            ExpectedTripPackets::matches_packets,
            NativeMysqlStore::trip_evidence,
            NativeMysqlStore::commit_trip_current,
            seal_live,
            seal_fresh,
        ));
    }
}
