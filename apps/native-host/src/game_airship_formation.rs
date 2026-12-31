//! A104 detached proposal-only current own formation comparator.
//! Future private child of game_airship_first_fleet, not registered.
//! Independent proof bound immediately after actual successful A103 N2072,
//! then actual successful C1715. No account credential hash, packet send,
//! broad formation authority or independent active route; private exact
//! first formation seal only.
#[path = "game_airship_first_navigation.rs"]
pub(super) mod navigation_preview;
pub(crate) use navigation_preview::NavigationWrite;
#[path = "game_airship_first_purchase.rs"]
pub(super) mod purchase_delivery;
pub(crate) use purchase_delivery::TradeWrite;
#[path = "game_airship_rumor_candidate.rs"]
pub(super) mod rumor_delivery;
pub(crate) use rumor_delivery::RumorWrite;

use super::*;
use crate::airship_first_fleet::formation::{self, ExpectedFormation};
// Future store module re-exports only this private evidence type.
use crate::store::{FormationEvidence, KnownFormation};
use std::{collections::BTreeSet, sync::MutexGuard};

const EMPTY_REQUEST: [i32; 7] = [2557, 4, -1, -1, -1, -1, -1];

fn current_active(
    session: &Session,
    services: &Services,
    state: &State,
    identity: &OwnerDay,
    profile: &Profile,
    selection: bool,
) -> bool {
    state.active_seen
        && state.active_verified.as_ref() == Some(identity)
        && profile.kind == Kind::Active
        && binding(session, services, selection).as_ref() == Some(&identity.binding)
        && capture_profile(services).as_ref() == Some(profile)
        && trusted_seconds(services).ok().and_then(day) == Some(identity.day)
}

fn evidence(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
) -> Option<FormationEvidence> {
    let cached = session.owner_snapshot.as_ref()?;
    services
        .store
        .formation_evidence(
            cached,
            &identity.binding.account,
            identity.binding.character,
        )
        .ok()
}

struct Publication {
    identity: OwnerDay,
    profile: Profile,
    prior: FormationEvidence,
}

/// Opaque private observed publication, not a writable token. Only the
/// actual A103 successful N2072 sender may call the future constructor
/// immediately after real successful output and state.active_verified.
/// Initial canonical fleet only; formed/unknown shapes cannot mint.
pub(super) struct FormationPublished(Publication);
impl FormationPublished {
    pub(super) fn matches_observed(&self, profile: Option<&Profile>) -> bool {
        profile == Some(&self.0.profile)
    }
}

pub(super) fn capture_actual_publication(
    session: &Session,
    services: &Services,
    state: &State,
    published_profile: &Profile,
    published_identity: &OwnerDay,
    actually_sent_n2072: &[u8],
) -> Option<FormationPublished> {
    // These are the exact verified prior profile and identity used by
    // the actual A103 sender, not a fresh replacement generation.
    let profile = published_profile.clone();
    let identity = published_identity.clone();
    let today = identity.day;
    if !current_active(session, services, state, &identity, &profile, true) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let headers = services.pending_mail_headers.lock().ok()?;
    if !headers.is_empty() {
        return None;
    }
    let prior = evidence(session, services, &identity)?;
    if shared.as_ref() != Some(prior.document()) {
        return None;
    }
    let empty = EMPTY_REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let anchor = crate::journey::service_day(0).ok()?;
    let ExpectedFormation::Refusal { full_panel, .. } = formation::expected_formation(
        prior.document(),
        &identity.binding.account,
        today,
        anchor,
        &empty,
    )
    .ok()??
    else {
        return None;
    };
    if full_panel != actually_sent_n2072
        || evidence(session, services, &identity).as_ref() != Some(&prior)
        || !current_active(session, services, state, &identity, &profile, true)
    {
        return None;
    }
    Some(FormationPublished(Publication {
        identity,
        profile,
        prior,
    }))
}

/// Actual successful ready observation only. A normal current C1715
/// merely consumes the former actual publication witness; it cannot
/// create one from a saved fleet or activity edit. A future private
/// lifecycle holder must clear both token types on actual C3/C7/C4,
/// displacement, profile change or retirement.
pub(super) struct FormationReady(Publication);
impl FormationReady {
    pub(super) fn matches_observed(&self, profile: Option<&Profile>) -> bool {
        profile == Some(&self.0.profile)
    }
}

pub(super) fn observe_actual_ready(
    session: &Session,
    services: &Services,
    state: &State,
    published: FormationPublished,
) -> Option<FormationReady> {
    let prior = published.0;
    if !current_active(
        session,
        services,
        state,
        &prior.identity,
        &prior.profile,
        false,
    ) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let headers = services.pending_mail_headers.lock().ok()?;
    if !headers.is_empty()
        || shared.as_ref() != Some(prior.prior.document())
        || evidence(session, services, &prior.identity).as_ref() != Some(&prior.prior)
        || !current_active(
            session,
            services,
            state,
            &prior.identity,
            &prior.profile,
            false,
        )
    {
        return None;
    }
    Some(FormationReady(prior))
}

/// Detached hypothetical source image. All fields private. No writer,
/// packet bytes publication, arbitrary desired document or capability.
/// The expected next document is never passed to a store.
struct FormationProposal {
    image: ExpectedFormation,
}

/// Source exact request comparison only, after actual publication
/// and ready. Current typed indexed owner Id+ordinal and raw physical
/// world/role/document digests must equal the observed publication.
/// Unknown requests/another legal spend after formed are outside this
/// scope; no blanket denial, live state mutation or new authority.
fn compare_formation(
    session: &Session,
    services: &Services,
    state: &State,
    ready: &FormationReady,
    request: &[u8],
) -> Option<FormationProposal> {
    let p = &ready.0;
    if !current_active(session, services, state, &p.identity, &p.profile, false) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let headers = services.pending_mail_headers.lock().ok()?;
    if !headers.is_empty() || shared.as_ref() != Some(p.prior.document()) {
        return None;
    }
    let current = evidence(session, services, &p.identity)?;
    if current != p.prior {
        return None;
    }
    let anchor = crate::journey::service_day(0).ok()?;
    let image = formation::expected_formation(
        current.document(),
        &p.identity.binding.account,
        p.identity.day,
        anchor,
        request,
    )
    .ok()??;
    if evidence(session, services, &p.identity).as_ref() != Some(&current)
        || !current_active(session, services, state, &p.identity, &p.profile, false)
    {
        return None;
    }
    Some(FormationProposal { image })
}

/// Source refusal plan only for the three already observed source choices
/// on the exact initial current own image. No other choice is denied by
/// this helper and no publication is performed.
pub(super) fn prepare_refusal(
    session: &Session,
    services: &Services,
    state: &State,
    ready: &FormationReady,
    request: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    let proposal = compare_formation(session, services, state, ready, request)?;
    let p = &ready.0;
    // The scoped comparison has released cache/header locks. Recheck
    // current owner/profile and exact physical prior immediately before
    // the future actual sender uses either response body.
    if evidence(session, services, &p.identity).as_ref() != Some(&p.prior)
        || !current_active(session, services, state, &p.identity, &p.profile, false)
    {
        return None;
    }
    match proposal.image {
        ExpectedFormation::Refusal { full_panel, ack } => Some((full_panel, ack)),
        ExpectedFormation::First { .. } => None,
    }
}

/// One source first-formation write seal. Only the actual published and
/// ready private witness may construct it; actual shared locks are held
/// through SQL CAS and known cache adoption. No arbitrary document field
/// and no public constructor. The future actual command caller consumes
/// the ready marker on any positive attempt, never retries unknown.
pub(crate) struct FormationWrite<'a> {
    ready: FormationReady,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    request: [u8; 28],
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}

impl FormationWrite<'_> {
    pub(crate) fn prior(&self) -> &FormationEvidence {
        &self.ready.0.prior
    }
    pub(crate) fn day(&self) -> i32 {
        self.ready.0.identity.day
    }
    pub(crate) fn request(&self) -> &[u8] {
        &self.request
    }

    /// Current actor/config/day immediately before SQL UPDATE and COMMIT,
    /// no SQL or new cache acquisition (the actual guards are held).
    pub(crate) fn still_current(&self) -> bool {
        let p = &self.ready.0;
        self.pending.is_empty()
            && self.shared.as_ref() == Some(p.prior.document())
            && current_active(
                self.session,
                self.services,
                self.state,
                &p.identity,
                &p.profile,
                false,
            )
    }

    /// Known commit is durable even if the owner/profile is displaced.
    /// Cache coherence only; never a packet or future admission.
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownFormation) {
        *self.shared = Some(known.saved().clone());
    }
}

pub(super) struct FormationContext {
    identity: OwnerDay,
    profile: Profile,
}
impl FormationReady {
    pub(super) fn context(&self) -> FormationContext {
        FormationContext {
            identity: self.0.identity.clone(),
            profile: self.0.profile.clone(),
        }
    }
}

/// Only exact source first legal slot0. The prior marker is consumed by
/// value, after a future actual command holder takes it from its private
/// state. Unknown/malformed/three negatives are not writes here.
pub(super) fn seal_first_formation<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    ready: FormationReady,
    request: &[u8],
) -> Option<FormationWrite<'a>> {
    let request: [u8; 28] = request.try_into().ok()?;
    let p = &ready.0;
    if !current_active(session, services, state, &p.identity, &p.profile, false) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(p.prior.document()) {
        return None;
    }
    let current = evidence(session, services, &p.identity)?;
    if current != p.prior {
        return None;
    }
    let anchor = crate::journey::service_day(0).ok()?;
    if !matches!(
        formation::expected_formation(
            current.document(),
            &p.identity.binding.account,
            p.identity.day,
            anchor,
            &request
        )
        .ok()?,
        Some(ExpectedFormation::First { .. })
    ) {
        return None;
    }
    if evidence(session, services, &p.identity).as_ref() != Some(&current)
        || !current_active(session, services, state, &p.identity, &p.profile, false)
    {
        return None;
    }
    Some(FormationWrite {
        ready,
        session,
        services,
        state,
        request,
        shared,
        pending,
    })
}

/// After actual known commit with cache already adopted, exact current
/// formed readback and typed physical equality. Return source response
/// bytes for future actual sender only; this draft never publishes.
pub(super) fn verify_known_formation(
    session: &Session,
    services: &Services,
    state: &State,
    context: &FormationContext,
    known: &KnownFormation,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let identity = &context.identity;
    if !current_active(session, services, state, identity, &context.profile, false) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(known.saved()) {
        return None;
    }
    let cached = session.owner_snapshot.as_ref()?;
    let read = || {
        services
            .store
            .formed_formation_evidence(
                cached,
                &identity.binding.account,
                identity.binding.character,
                identity.day,
            )
            .ok()
    };
    let current = read()?;
    if !known.matches_formed(&current)
        || read().as_ref() != Some(&current)
        || !current_active(session, services, state, identity, &context.profile, false)
    {
        return None;
    }
    let (dock, ack) = known.packets();
    Some((dock.to_vec(), ack.to_vec()))
}

/// Separate read-only exact formed2 display. Future caller may invoke
/// only within existing A103 real successful C4 prior Adventure proof,
/// or actual C1715 reopen from the same already published own identity.
/// No first-formation publication/ready marker can be minted from this.
pub(super) struct FormedDisplay {
    identity: OwnerDay,
    profile: Profile,
    evidence: FormationEvidence,
    body: Vec<u8>,
    selection: bool,
}

fn formed_current(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
    selection: bool,
) -> bool {
    profile.kind == Kind::Active
        && binding(session, services, selection).as_ref() == Some(&identity.binding)
        && capture_profile(services).as_ref() == Some(profile)
        && trusted_seconds(services).ok().and_then(day) == Some(identity.day)
}

pub(super) fn prepare_formed_display(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
    selection: bool,
) -> Option<FormedDisplay> {
    if !formed_current(session, services, identity, profile, selection) {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() {
        return None;
    }
    let cached = session.owner_snapshot.as_ref()?;
    let read = || {
        services
            .store
            .formed_formation_evidence(
                cached,
                &identity.binding.account,
                identity.binding.character,
                identity.day,
            )
            .ok()
    };
    let first = read()?;
    if shared.as_ref() != Some(first.document()) {
        return None;
    }
    let anchor = crate::journey::service_day(0).ok()?;
    let body = formation::retained_formed_body(
        first.document(),
        &identity.binding.account,
        identity.day,
        anchor,
    )
    .ok()??;
    if read().as_ref() != Some(&first)
        || !formed_current(session, services, identity, profile, selection)
    {
        return None;
    }
    Some(FormedDisplay {
        identity: identity.clone(),
        profile: profile.clone(),
        evidence: first,
        body,
        selection,
    })
}

impl FormedDisplay {
    /// Current exact source formed-only metadata before one existing N2072
    /// send; no new packet kind/authority. Future caller alone performs
    /// actual write and existing A103 Added marker transition.
    pub(super) fn body_before_send<'a>(
        &'a self,
        session: &Session,
        services: &Services,
    ) -> Option<&'a [u8]> {
        let cached = session.owner_snapshot.as_ref()?;
        let fresh = services
            .store
            .formed_formation_evidence(
                cached,
                &self.identity.binding.account,
                self.identity.binding.character,
                self.identity.day,
            )
            .ok()?;
        if fresh != self.evidence
            || !formed_current(
                session,
                services,
                &self.identity,
                &self.profile,
                self.selection,
            )
        {
            return None;
        }
        Some(&self.body)
    }
}
