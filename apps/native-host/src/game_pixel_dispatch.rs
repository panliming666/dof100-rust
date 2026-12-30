//! A095 exact current-own first dispatch and fresh returned projection.
//! No explicit manual return, repeat dispatch, battle, rewards or assets.
//! Future caller must record only after successful actual A091 first-entry
//! publication, and clear on selection/exit/changed profile or due visitor.
#[path = "game_pixel_boss_refusal.rs"]
pub(super) mod boss_refusal;
#[path = "game_pixel_free_shop.rs"]
pub(super) mod free_shop;
#[path = "game_pixel_jar_down_refusal.rs"]
pub(super) mod jar_down_refusal;
pub(crate) use free_shop::{ProductCommitProposal, ProductFingerprint, ProductSqlPrior};
#[path = "game_pixel_manual_recall.rs"]
pub(super) mod manual_recall_delivery;
pub(crate) use manual_recall_delivery::TripWrite;

use super::*;
use std::sync::Arc;

pub(super) struct FirstEntry {
    identity: Identity,
    profile: ExactProfile,
    committed: JourneyDocument,
    physical: NativeAccountSnapshot,
}

impl FirstEntry {
    pub(super) fn gear_refusal_prior(
        &self,
        identity: &Identity,
        profile: &ExactProfile,
    ) -> Option<(&NativeAccountSnapshot, &JourneyDocument)> {
        (self.identity == *identity && self.profile == *profile)
            .then_some((&self.physical, &self.committed))
    }
    pub(super) fn matches_observed(&self, observed: Option<&ExactProfile>) -> bool {
        observed == Some(&self.profile)
    }
}

// Only existing private actual successful A091 commit object may provide
// the prior. This is NOT called by fixtures or source receipts. In future
// apply_entry caller invoke only after successful N1940 and ACK delivery.
pub(super) fn remember_published_first_entry(committed: &CommittedEntry) -> Option<FirstEntry> {
    let row = committed.snapshot.characters.first()?;
    let book = committed
        .saved
        .document
        .as_ref()?
        .get("Festivals")?
        .get(&row.account_id)?;
    if book["Town601"]["Version"].as_i64() != Some(1)
        || !pixel_entry::exact_entered_archive(book, committed.identity.day)
        || committed.profile.kind != Kind::Active
    {
        return None;
    }
    Some(FirstEntry {
        identity: committed.identity.clone(),
        profile: committed.profile.clone(),
        committed: committed.saved.clone(),
        physical: committed.snapshot.clone(),
    })
}

// Opaque game proof: only this future private bridge can construct it.
// The caller must hold the existing auction and pending-header locks
// throughout planning and CAS; this helper does not write or emit.
pub(crate) struct VerifiedFirstDispatch {
    snapshot: NativeAccountSnapshot,
    document: JourneyDocument,
    owner: String,
    role: u16,
    day: i32,
}
impl VerifiedFirstDispatch {
    pub(crate) fn snapshot(&self) -> &NativeAccountSnapshot {
        &self.snapshot
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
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

pub(super) fn verify_current_first_receipt(
    session: &Session,
    services: &Services,
    state: &State,
    prior: &FirstEntry,
    shared: &std::sync::MutexGuard<'_, Option<JourneyDocument>>,
    pending: &std::sync::MutexGuard<'_, std::collections::BTreeSet<(u16, String)>>,
) -> io::Result<Option<VerifiedFirstDispatch>> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    let seconds = now_seconds(services)?;
    if !pending.is_empty()
        || state.visitor_due_unverified
        || !state
            .shown
            .as_ref()
            .is_some_and(|s| s.identity == prior.identity && s.profile == prior.profile)
        || !state
            .market
            .as_ref()
            .is_some_and(|(identity, due)| identity == &prior.identity && seconds < *due)
        || !current(
            session,
            services,
            &prior.profile,
            row,
            &prior.identity,
            false,
        )?
    {
        return Ok(None);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(None);
    };
    if saved != prior.committed || !cache_equal(&saved, shared) {
        return Ok(None);
    }
    let Some(snapshot) =
        checked_snapshot(session, services, row, &prior.identity.binding).map_err(db)?
    else {
        return Ok(None);
    };
    if !same_physical(&snapshot, &prior.physical)
        || !current(
            session,
            services,
            &prior.profile,
            row,
            &prior.identity,
            false,
        )?
        || !state
            .market
            .as_ref()
            .is_some_and(|(_, due)| now_seconds(services).is_ok_and(|now| now < *due))
    {
        return Ok(None);
    }
    Ok(Some(VerifiedFirstDispatch {
        snapshot,
        document: saved,
        owner: row.account_id.clone(),
        role: row.id,
        day: prior.identity.day,
    }))
}

use crate::pixel_entry::dispatch as core_dispatch;

// Future one per actually authenticated fresh connection, not a C4 reset.
// Call only immediately after real ordinary successful C1 consumed login.
// A subsequent invalid C4 must not mint a new connection or cutoff; the
// first actual attempted projection consumes this marker fail closed.
pub(super) struct FreshConnection {
    peer: u32,
    endpoint: Arc<crate::online_delivery::PeerEndpoint>,
    account: String,
}
pub(super) fn capture_new_auth(session: &Session) -> Option<FreshConnection> {
    if session.selected.is_some()
        || session.verified_mac.is_none()
        || session.channel_reconnect
        || session.rejected
    {
        return None;
    }
    Some(FreshConnection {
        peer: session.peer,
        endpoint: session.endpoint.clone(),
        account: session.account.clone().filter(|owner| !owner.is_empty())?,
    })
}
struct FreshProjection {
    identity: Identity,
    profile: ExactProfile,
    physical: NativeAccountSnapshot,
    document: JourneyDocument,
}
pub(super) struct FreshShown {
    projection: FreshProjection,
    ready: Option<ReadyProjection>,
}
struct ReadyProjection;
impl FreshShown {
    // Caller observes full current typed profile on every actual command.
    // Invalid/changed profile or genuine retirement must discard the whole
    // marker; do not restore it merely because the operator reopened.
    pub(super) fn matches_observed(&self, observed: Option<&ExactProfile>) -> bool {
        observed == Some(&self.projection.profile)
    }
}

// Future caller invokes only after actual successful first C4/adopt and
// real peer binding, with the captured exact C4 profile and id; must
// consume fresh marker even on failed/unsupported projection. This sends
// only the existing own N108 (if changed) and returned display N1940,
// never writes the archive. Subsequent current-ready stage remains separate.
pub(super) fn publish_fresh_returned_view(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    fresh: FreshConnection,
    captured_id: u16,
    captured: &ExactProfile,
) -> io::Result<Option<FreshShown>> {
    if fresh.peer != session.peer
        || !Arc::ptr_eq(&fresh.endpoint, &session.endpoint)
        || session.account.as_deref() != Some(fresh.account.as_str())
        || captured.kind != Kind::Active
    {
        return Ok(None);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(None);
    };
    if row.id != captured_id || row.account_id != fresh.account {
        return Ok(None);
    }
    let Some(binding) = owner_binding(session, services, true)? else {
        return Ok(None);
    };
    let identity = Identity {
        binding,
        day: day(now_seconds(services)?)?,
    };
    if !current(session, services, captured, &row, &identity, true)? {
        return Ok(None);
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
        return Ok(None);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(None);
    };
    if !cache_equal(&saved, &shared) {
        return Ok(None);
    }
    let Some(snapshot) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(None);
    };
    // Actual persisted source-equivalent prior active trip, exact own
    // version2/NextTrip1/hero role. This is the only allowed first-read
    // cutoff; no caller time/trip/owner field or imported source book.
    let Some(body) =
        core_dispatch::projected_relogin(&saved, &row.account_id, row.id, identity.day)
            .map_err(db)?
    else {
        return Ok(None);
    };
    if !current(session, services, captured, &row, &identity, true)? {
        return Ok(None);
    }
    let Some(fresh_physical) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(None);
    };
    if !same_physical(&snapshot, &fresh_physical)
        || services.store.load_journey_document().ok().as_ref() != Some(&saved)
        || !current(session, services, captured, &row, &identity, true)?
    {
        return Ok(None);
    }
    visibility(writer, session, captured)?;
    if !current(session, services, captured, &row, &identity, true)? {
        return Ok(None);
    }
    panel(writer, &body)?;
    Ok(Some(FreshShown {
        projection: FreshProjection {
            identity,
            profile: captured.clone(),
            physical: snapshot,
            document: saved,
        },
        ready: None,
    }))
}

// Future caller invokes only after actual successful C1715 current-ready
// publication, not synthetic ready bool or prior source receipt.
pub(super) fn observe_actual_ready(
    shown: &mut FreshShown,
    session: &Session,
    services: &Services,
) -> io::Result<bool> {
    shown.ready = None;
    let p = &shown.projection;
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    if !current(session, services, &p.profile, row, &p.identity, false)? {
        return Ok(false);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let Some(snapshot) =
        checked_optional_snapshot(session, services, row, &p.identity.binding).map_err(db)?
    else {
        return Ok(false);
    };
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(false);
    };
    if !pending.is_empty()
        || !same_physical(&snapshot, &p.physical)
        || saved != p.document
        || !cache_equal(&saved, &shared)
        || !current(session, services, &p.profile, row, &p.identity, false)?
    {
        return Ok(false);
    }
    shown.ready = Some(ReadyProjection);
    Ok(true)
}
pub(crate) struct VerifiedReloginReturn {
    snapshot: NativeAccountSnapshot,
    document: JourneyDocument,
    owner: String,
    role: u16,
    day: i32,
}
impl VerifiedReloginReturn {
    pub(crate) fn snapshot(&self) -> &NativeAccountSnapshot {
        &self.snapshot
    }
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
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

// Exact next actual entry only, with the same durable active trip and same
// current owner as already delivered fresh projection. No other actions,
// no eager C4 write. Caller retains both actual mutex guards through CAS
// and must clear witness on known commit or any unknown/stale result.
pub(super) fn verify_projected_return(
    session: &Session,
    services: &Services,
    state: &State,
    shown: &FreshShown,
    shared: &std::sync::MutexGuard<'_, Option<JourneyDocument>>,
    pending: &std::sync::MutexGuard<'_, std::collections::BTreeSet<(u16, String)>>,
) -> io::Result<Option<VerifiedReloginReturn>> {
    let p = &shown.projection;
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    if shown.ready.is_none()
        || !pending.is_empty()
        || state.market.is_some()
        || state.visitor_due_unverified
        || !current(session, services, &p.profile, row, &p.identity, false)?
    {
        return Ok(None);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(None);
    };
    if saved != p.document || !cache_equal(&saved, shared) {
        return Ok(None);
    }
    let Some(snapshot) =
        checked_snapshot(session, services, row, &p.identity.binding).map_err(db)?
    else {
        return Ok(None);
    };
    if !same_physical(&snapshot, &p.physical)
        || !current(session, services, &p.profile, row, &p.identity, false)?
    {
        return Ok(None);
    }
    Ok(Some(VerifiedReloginReturn {
        snapshot,
        document: saved,
        owner: row.account_id.clone(),
        role: row.id,
        day: p.identity.day,
    }))
}

// Private exact current owner transaction wrapper; callers below only
// produce opaque PixelEntryWrite from actual game proof. No generic writer.
enum CommitResult {
    Committed(JourneyDocument),
    DefiniteUnchanged,
    Silent,
}
struct CommitWitness<'a> {
    profile: &'a ExactProfile,
    identity: &'a Identity,
    snapshot: &'a NativeAccountSnapshot,
    expected: &'a JourneyDocument,
    dispatch_due: Option<i64>,
}
fn commit_plan(
    session: &Session,
    services: &Services,
    witness: &CommitWitness<'_>,
    shared: &mut Option<JourneyDocument>,
    plan: pixel_entry::PixelEntryWrite,
) -> io::Result<CommitResult> {
    let CommitWitness {
        profile,
        identity,
        snapshot,
        expected,
        dispatch_due,
    } = *witness;
    let Some(row) = session.selected.as_ref() else {
        return Ok(CommitResult::Silent);
    };
    if !current(session, services, profile, row, identity, false)? {
        return Ok(CommitResult::Silent);
    }
    // A095 first assignment is only the actual before-due scope. Check
    // the trusted current host time at the final pre-CAS boundary; no
    // postcommit deadline denial and no gate on fresh projected entry.
    if let Some(due) = dispatch_due
        && now_seconds(services)? >= due
    {
        return Ok(CommitResult::Silent);
    }
    match services.store.commit_pixel_entry_current(plan) {
        Ok(committed) => {
            *shared = Some(committed.clone());
            Ok(CommitResult::Committed(committed))
        }
        Err(StoreError::CommitOutcomeUnknown) => Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => {
            let Ok(fresh) = services.store.load_journey_document() else {
                return Ok(CommitResult::Silent);
            };
            let Ok(Some(physical)) = checked_snapshot(session, services, row, &identity.binding)
            else {
                return Ok(CommitResult::Silent);
            };
            if fresh != *expected
                || !same_physical(&physical, snapshot)
                || !current(session, services, profile, row, identity, false)?
            {
                return Ok(CommitResult::Silent);
            }
            Ok(CommitResult::DefiniteUnchanged)
        }
    }
}
fn publish_committed(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    witness: &CommitWitness<'_>,
    saved: &JourneyDocument,
    packets: &[EntryPacket],
) -> io::Result<bool> {
    let CommitWitness {
        profile,
        identity,
        snapshot,
        ..
    } = *witness;
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    if !current(session, services, profile, row, identity, false)? {
        return Ok(false);
    }
    let Some(fresh) = checked_snapshot(session, services, row, &identity.binding).map_err(db)?
    else {
        return Ok(false);
    };
    if !same_physical(&fresh, snapshot)
        || services.store.load_journey_document().ok().as_ref() != Some(saved)
        || !current(session, services, profile, row, identity, false)?
    {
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
fn refusal(writer: &mut SharedWriter, request: &[u8]) -> io::Result<()> {
    let packet = if pixel_entry::exact_entry_request(request) {
        pixel_entry::exact_entry_refusal(request)
    } else {
        core_dispatch::exact_refusal(request)
    }
    .map_err(db)?;
    writer.write_packet(
        MessageKey {
            class: packet.class,
            opcode: packet.opcode,
        },
        &packet.body,
        packet.compressed,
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
    // Exact original projected-return refusal only; no explicit manual
    // return or route switch included in this narrow lifecycle.
    if core_dispatch::exact_projected_return_request(request) {
        return refusal(writer, request);
    }
    let Some(prior) = state.first_dispatch.take() else {
        return refusal(writer, request);
    };
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let Some(proof) =
        verify_current_first_receipt(session, services, state, &prior, &shared, &pending)?
    else {
        return refusal(writer, request);
    };
    let Some(plan) = core_dispatch::plan(&proof, request).map_err(db)? else {
        return refusal(writer, request);
    };
    let Some((owner, due)) = state.market.as_ref() else {
        return refusal(writer, request);
    };
    if owner != &prior.identity {
        return refusal(writer, request);
    }
    let witness = CommitWitness {
        profile: &prior.profile,
        identity: &prior.identity,
        snapshot: proof.snapshot(),
        expected: proof.document(),
        dispatch_due: Some(*due),
    };
    let result = commit_plan(session, services, &witness, &mut shared, plan.write)?;
    drop(pending);
    drop(shared);
    match result {
        CommitResult::Silent => Ok(()),
        CommitResult::DefiniteUnchanged => {
            state.first_dispatch = Some(prior);
            refusal(writer, request)
        }
        CommitResult::Committed(saved) => {
            // Source actual dispatch does not rearm/change market timer.
            // Existing A091 due block and canonical visitor guard remain;
            // the active trip is not a canonical visitor-eligible book.
            let sent =
                publish_committed(writer, session, services, &witness, &saved, &plan.packets)?;
            if sent
                && manual_exact_dispatch
                && let Some(tick) = state.manual_entry_tick.take()
            {
                state.manual_live = manual_recall_delivery::observe_actual_first_dispatch(
                    session,
                    services,
                    state,
                    manual_recall_delivery::PublishedDispatch {
                        witness: &witness,
                        saved: &saved,
                        actual_request: request,
                        actually_sent: &plan.packets,
                        actual_entry_tick: tick,
                    },
                );
            }
            Ok(())
        }
    }
}

pub(super) fn apply_projected_entry(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    request: &[u8],
) -> io::Result<bool> {
    let Some(shown) = state.fresh_shown.take() else {
        return Ok(false);
    };
    if shown.ready.is_none() {
        // No actual C1715 yet. Read-only fresh projection is not entry
        // authority. The eventual actual ready callback revalidates all.
        state.fresh_shown = Some(shown);
        refusal(writer, request)?;
        return Ok(true);
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let Some(proof) = verify_projected_return(session, services, state, &shown, &shared, &pending)?
    else {
        refusal(writer, request)?;
        return Ok(true);
    };
    let Some(plan) = core_dispatch::plan_projected_return(&proof, request).map_err(db)? else {
        refusal(writer, request)?;
        return Ok(true);
    };
    let p = &shown.projection;
    let witness = CommitWitness {
        profile: &p.profile,
        identity: &p.identity,
        snapshot: proof.snapshot(),
        expected: proof.document(),
        dispatch_due: None,
    };
    let result = commit_plan(session, services, &witness, &mut shared, plan.write)?;
    drop(pending);
    drop(shared);
    match result {
        CommitResult::Silent => {}
        CommitResult::DefiniteUnchanged => {
            state.fresh_shown = Some(shown);
            refusal(writer, request)?;
        }
        CommitResult::Committed(saved) => {
            // The ordinary source entry starts a true fresh ten second
            // deadline. A094 first-default visitor guard intentionally
            // excludes this returned nonempty roster; no guest is minted.
            let seconds = now_seconds(services)?;
            if day(seconds)? != p.identity.day {
                return Ok(true);
            }
            let due = seconds
                .checked_add(10)
                .ok_or_else(|| db(StoreError::InvalidRecord))?;
            state.market = Some((p.identity.clone(), due));
            let _ = publish_committed(writer, session, services, &witness, &saved, &plan.packets)?;
        }
    }
    Ok(true)
}
