//! Exact A144 current ordinary first daily side claim and source refusal.
//! Actual published A091 first-entry witness before the real first visitor
//! due guard, same current owner/profile/day, dedicated document-only CAS.
//! No generic activity/reward/mail attachment entry or source-state import.
use super::{
    CommittedEntry, ExactProfile, Identity, Kind, Services, Session, State, cache_equal, current,
    day, now_seconds, optional_read_scope, owner_binding, panel, profile, visibility,
};
use crate::{
    online_delivery::SharedWriter,
    pixel_daily_side_claim::{self, ExpectedDailyClaim},
    pixel_entry,
    store::{CharacterRecord, DailyClaimRead, JourneyDocument, KnownDailyClaim, StoreError},
};
use dof100_wire::MessageKey;
use std::{collections::BTreeSet, io, sync::MutexGuard};

#[derive(Clone)]
struct PublicationFence {
    identity: Identity,
    profile: ExactProfile,
    row: CharacterRecord,
    actual_publication_tick: i64,
    deadline: i64,
}
pub(super) struct DailyClaimWitness {
    fence: PublicationFence,
    prior: JourneyDocument,
    entry_read: DailyClaimRead,
}

fn entry_ack() -> [u8; 45] {
    let mut ack = [0u8; 45];
    ack[0] = 1;
    for (i, value) in [601i32, 14, 1].into_iter().enumerate() {
        let at = 1 + i * 4;
        ack[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    ack
}

/// Original actual current committed first A091 entry only. Parent must
/// invoke this exclusively after both real entry packets were written,
/// never after an inferred cache display, replay, failed or unknown save.
pub(super) fn remember_after_published_first_entry(
    committed: &CommittedEntry,
    session: &Session,
    services: &Services,
    state: &State,
) -> io::Result<Option<DailyClaimWitness>> {
    let tick = services.clock.monotonic_millis()?;
    if tick < 0 {
        return Ok(None);
    }
    let Some(selected) = session.selected.as_ref() else {
        return Ok(None);
    };
    let Some(row) = committed.snapshot.characters.first() else {
        return Ok(None);
    };
    if committed.snapshot.characters.len() != 1
        || committed.snapshot.account.id != row.account_id
        || row.account_id != committed.identity.binding.account
        || row.id != committed.identity.binding.character
        || selected.id != row.id
        || selected.account_id != row.account_id
        || committed.profile.kind != Kind::Active
        || state.visitor_due_unverified
        || !current(
            session,
            services,
            &committed.profile,
            selected,
            &committed.identity,
            false,
        )?
    {
        return Ok(None);
    }
    let deadline = committed
        .server_seconds
        .checked_add(8)
        .ok_or_else(|| super::db(StoreError::InvalidRecord))?;
    let due = committed
        .server_seconds
        .checked_add(10)
        .ok_or_else(|| super::db(StoreError::InvalidRecord))?;
    let actual_now = now_seconds(services)?;
    if actual_now < committed.server_seconds
        || actual_now >= deadline
        || !state
            .market
            .as_ref()
            .is_some_and(|(identity, at)| identity == &committed.identity && *at == due)
        || committed
            .saved
            .document
            .as_ref()
            .is_none_or(|doc| doc["Festivals"][row.account_id.as_str()]["Town601"]["Version"] != 1)
    {
        return Ok(None);
    }
    let Some(panel) =
        pixel_entry::projection(&committed.saved, &row.account_id, committed.identity.day)
            .map_err(super::db)?
    else {
        return Ok(None);
    };
    let [published, ack] = committed.packets.as_slice() else {
        return Ok(None);
    };
    if published.class != 0
        || published.opcode != 1940
        || published.compressed
        || published.body != panel
        || ack.class != 1
        || ack.opcode != 681
        || ack.compressed
        || ack.body.as_slice() != entry_ack()
    {
        return Ok(None);
    }
    // Capture the dedicated own raw digests at the actual publication,
    // not for the first time when a later request tries to claim. An
    // unavailable optional observation creates no proof and does not
    // alter or retry the already completed genuine A091 response.
    let Ok(entry_read) =
        services
            .store
            .pixel_daily_claim_read(&row.account_id, row.id, committed.identity.day)
    else {
        return Ok(None);
    };
    if entry_read.world_revision() != committed.snapshot.revision
        || entry_read.row() != row
        || entry_read.document() != &committed.saved
        || !(committed.server_seconds..deadline).contains(&now_seconds(services)?)
        || !current(
            session,
            services,
            &committed.profile,
            selected,
            &committed.identity,
            false,
        )?
    {
        return Ok(None);
    }
    let after_tick = services.clock.monotonic_millis()?;
    if after_tick < tick || after_tick - tick >= 8_000 {
        return Ok(None);
    }
    Ok(Some(DailyClaimWitness {
        fence: PublicationFence {
            identity: committed.identity.clone(),
            profile: committed.profile.clone(),
            row: row.clone(),
            actual_publication_tick: tick,
            deadline,
        },
        prior: committed.saved.clone(),
        entry_read,
    }))
}
impl PublicationFence {
    fn current(&self, session: &Session, services: &Services, state: &State) -> io::Result<bool> {
        let Some(selected) = session.selected.as_ref() else {
            return Ok(false);
        };
        let now = now_seconds(services)?;
        let tick = services.clock.monotonic_millis()?;
        let due = self
            .deadline
            .checked_add(2)
            .ok_or_else(|| super::db(StoreError::InvalidRecord))?;
        Ok(!state.visitor_due_unverified
            && selected.id == self.row.id
            && selected.account_id == self.row.account_id
            && now >= self.deadline - 8
            && now < self.deadline
            && day(now)? == self.identity.day
            && tick >= self.actual_publication_tick
            && tick - self.actual_publication_tick < 8_000
            && state
                .market
                .as_ref()
                .is_some_and(|(identity, at)| identity == &self.identity && *at == due)
            && current(
                session,
                services,
                &self.profile,
                selected,
                &self.identity,
                false,
            )?)
    }
}

impl DailyClaimWitness {
    pub(super) fn matches_observed(&self, profile: Option<&ExactProfile>) -> bool {
        profile == Some(&self.fence.profile)
    }
    fn current(&self, session: &Session, services: &Services, state: &State) -> io::Result<bool> {
        self.fence.current(session, services, state)
    }
    /// Fixed source image only after independently fetched exact own prior.
    fn preview(
        &self,
        session: &Session,
        services: &Services,
        state: &State,
        fresh_row: &CharacterRecord,
        fresh_document: &JourneyDocument,
        body: &[u8],
    ) -> io::Result<Option<ExpectedDailyClaim>> {
        if !pixel_daily_side_claim::exact_request(body)
            || fresh_row != &self.fence.row
            || fresh_document != &self.prior
            || !self.current(session, services, state)?
        {
            return Ok(None);
        }
        let created = now_seconds(services)?;
        let expiry_base = now_seconds(services)?;
        if created < self.fence.deadline - 8
            || created >= self.fence.deadline
            || expiry_base >= self.fence.deadline
            || expiry_base < created
            || !self.current(session, services, state)?
        {
            return Ok(None);
        }
        pixel_daily_side_claim::expected_daily_claim(
            fresh_document,
            fresh_row,
            self.fence.identity.day,
            created,
            expiry_base,
            body,
        )
        .map_err(super::db)
    }
}

// The only constructor is the actual first-entry witness, consumed by value.
// This type has no public fields, Clone, serialization, or arbitrary image
// argument; only the private current owner caller and dedicated store.
pub(crate) struct VerifiedDailyClaim<'a> {
    witness: DailyClaimWitness,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    prior: DailyClaimRead,
    request: [u8; 12],
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}

impl DailyClaimWitness {
    /// Call under the existing command gate with the single
    /// actual first-entry witness removed from state. No retry or recovery
    /// of this witness after any result. Locks are acquired here, not from
    /// a caller-provided mutex or arbitrary cached snapshot.
    pub(super) fn seal<'a>(
        self,
        session: &'a Session,
        services: &'a Services,
        state: &'a State,
        body: &[u8],
    ) -> io::Result<Option<VerifiedDailyClaim<'a>>> {
        if !pixel_daily_side_claim::exact_request(body)
            || !self.current(session, services, state)?
        {
            return Ok(None);
        }
        let request: [u8; 12] = body
            .try_into()
            .map_err(|_| super::db(StoreError::InvalidRecord))?;
        let shared = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("shared auction cache"))?;
        let pending = services
            .pending_mail_headers
            .lock()
            .map_err(|_| io::Error::other("mail header cache"))?;
        if !pending.is_empty()
            || shared.as_ref() != Some(&self.prior)
            || !self.current(session, services, state)?
        {
            return Ok(None);
        }
        let prior = match services.store.pixel_daily_claim_read(
            &self.fence.row.account_id,
            self.fence.row.id,
            self.fence.identity.day,
        ) {
            Ok(read) => read,
            Err(StoreError::RevisionConflict) => return Ok(None),
            Err(error) => return Err(super::db(error)),
        };
        if prior != self.entry_read
            || prior.row() != &self.fence.row
            || prior.document() != &self.prior
            || !self.current(session, services, state)?
        {
            return Ok(None);
        }
        Ok(Some(VerifiedDailyClaim {
            witness: self,
            session,
            services,
            state,
            prior,
            request,
            shared,
            pending,
        }))
    }
}

impl VerifiedDailyClaim<'_> {
    pub(crate) fn prior(&self) -> &DailyClaimRead {
        &self.prior
    }
    pub(crate) fn day(&self) -> i32 {
        self.witness.fence.identity.day
    }

    /// Store calls only after world/document/own indexed SQL locks and
    /// exact fresh re-read; actual time is sampled here, not in a fixture.
    /// No arbitrary document, owner, clock, or reward input.
    pub(crate) fn locked_expected(
        &self,
        locked: &DailyClaimRead,
    ) -> Result<Option<ExpectedDailyClaim>, StoreError> {
        if locked != &self.prior
            || !self.pending.is_empty()
            || self.shared.as_ref() != Some(self.prior.document())
        {
            return Ok(None);
        }
        self.witness
            .preview(
                self.session,
                self.services,
                self.state,
                locked.row(),
                locked.document(),
                &self.request,
            )
            .map_err(|_| StoreError::Unavailable)
    }

    /// Recheck actual current scope as close to the write/commit as possible.
    /// No SQL or acquisition of auction/header locks occurs here.
    pub(crate) fn still_current(&self) -> Result<bool, StoreError> {
        if !self.pending.is_empty() || self.shared.as_ref() != Some(self.prior.document()) {
            return Ok(false);
        }
        self.witness
            .current(self.session, self.services, self.state)
            .map_err(|_| StoreError::Unavailable)
    }

    // Store calls only after known successful SQL commit. Adopt the
    // authoritative document even if the endpoint/profile just displaced;
    // this is cache coherence, not permission to publish packets.
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownDailyClaim) {
        *self.shared = Some(known.saved().clone());
    }
}

// Actual post-command/idle observation only when a private first-entry
// witness exists. No SQL or generic output. A changed owner/day/profile
// or shared document/header state retires this witness immediately.
pub(super) fn observe_current_owner(session: &mut Session, services: &Services) {
    let Some(witness) = session.pixel_entry.daily_claim.take() else {
        return;
    };
    let valid = witness
        .current(session, services, &session.pixel_entry)
        .unwrap_or(false)
        && services
            .auction
            .try_lock()
            .ok()
            .is_some_and(|cache| cache.as_ref() == Some(&witness.prior))
        && services
            .pending_mail_headers
            .try_lock()
            .ok()
            .is_some_and(|headers| headers.is_empty());
    if valid {
        session.pixel_entry.daily_claim = Some(witness);
    }
}

fn current_daily_identity(
    session: &Session,
    services: &Services,
    state: &State,
    initial: &ExactProfile,
) -> io::Result<Option<Identity>> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    let Some(binding) = owner_binding(session, services, false)? else {
        return Ok(None);
    };
    if !optional_read_scope(
        session.owner_snapshot.as_ref(),
        row,
        &binding.account,
        binding.character,
    )
    .map_err(super::db)?
    {
        return Ok(None);
    }
    let seconds = now_seconds(services)?;
    let identity = Identity {
        binding,
        day: day(seconds)?,
    };
    if state.closed_ready.as_ref() != Some(&identity)
        || !current(session, services, initial, row, &identity, false)?
    {
        return Ok(None);
    }
    let ready = match initial.kind {
        Kind::Closed => !state.active_seen,
        Kind::Active => {
            state.active_seen
                && !state.visitor_due_unverified
                && state.market.as_ref().is_none_or(|(owner, due)| {
                    owner == &identity && due.checked_sub(2).is_some_and(|limit| seconds < limit)
                })
                && state
                    .shown
                    .as_ref()
                    .is_some_and(|shown| shown.identity == identity && shown.profile == *initial)
        }
    };
    Ok(ready.then_some(identity))
}
fn read_own(session: &Session, services: &Services, identity: &Identity) -> Option<DailyClaimRead> {
    let cached = session.owner_snapshot.as_ref()?;
    let [row] = cached.characters.as_slice() else {
        return None;
    };
    if cached.account.id != identity.binding.account
        || row.id != identity.binding.character
        || row.account_id != identity.binding.account
        || row.slot != 0
    {
        return None;
    }
    let fresh = services
        .store
        .pixel_daily_claim_read(
            &identity.binding.account,
            identity.binding.character,
            identity.day,
        )
        .ok()?;
    (fresh.world_revision() == cached.revision && fresh.row() == row).then_some(fresh)
}
fn write_packets(
    writer: &mut SharedWriter,
    packets: Vec<crate::town_entry::EntryPacket>,
) -> io::Result<()> {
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
/// Real closed-ready -> active C1715 read-only publication, before the
/// generic old projection. Exact known own unclaimed daily archive only.
/// No initial-active C4, extra N108, reward, or new ready capability.
pub(super) fn publish_claimed_reopen(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
    initial: &ExactProfile,
    identity: &Identity,
) -> io::Result<bool> {
    if initial.kind != Kind::Active || state.closed_ready.as_ref() != Some(identity) {
        return Ok(false);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(false);
    };
    if !optional_read_scope(
        session.owner_snapshot.as_ref(),
        &row,
        &identity.binding.account,
        identity.binding.character,
    )
    .map_err(super::db)?
        || !current(session, services, initial, &row, identity, false)?
    {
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
    if !pending.is_empty() {
        return Ok(false);
    }
    let Some(fresh) = read_own(session, services, identity) else {
        return Ok(false);
    };
    if !cache_equal(fresh.document(), &shared) {
        return Ok(false);
    }
    let Some(body) = pixel_daily_side_claim::exact_claimed_projection(
        fresh.document(),
        fresh.row(),
        identity.day,
        now_seconds(services)?,
    )
    .map_err(super::db)?
    else {
        return Ok(false);
    };
    if read_own(session, services, identity).as_ref() != Some(&fresh)
        || !current(session, services, initial, &row, identity, false)?
    {
        return Ok(false);
    }
    drop(pending);
    drop(shared);
    if !current(session, services, initial, &row, identity, false)? {
        return Ok(false);
    }
    visibility(writer, session, initial)?;
    if !current(session, services, initial, &row, identity, false)? {
        return Ok(true);
    }
    panel(writer, &body)?;
    if current(session, services, initial, &row, identity, false)? {
        state.shown = Some(super::Shown {
            identity: identity.clone(),
            profile: initial.clone(),
        });
    }
    Ok(true)
}

/// Current exact C680 only. Existing nonmatching/unsupported requests
/// fall through unchanged. The single actual A091 witness is consumed
/// once, and only a known exact committed own document may publish success.
pub(super) fn try_claim(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    if !pixel_daily_side_claim::exact_request(body) {
        return Ok(false);
    }
    let Some(initial) = profile(services)? else {
        return Ok(false);
    };
    let Some(identity) = current_daily_identity(session, services, state, &initial)? else {
        return Ok(false);
    };
    if initial.kind == Kind::Active
        && let Some(witness) = state.daily_claim.take()
    {
        let fence = witness.fence.clone();
        if let Some(opaque) = witness.seal(session, services, state, body)? {
            let known = match services.store.commit_pixel_daily_claim_current(opaque) {
                Ok(known) => known,
                Err(StoreError::CommitOutcomeUnknown) => {
                    return Err(super::db(StoreError::CommitOutcomeUnknown));
                }
                Err(_) => return Ok(true),
            };
            // Known cache adoption already happened inside the store. A
            // second exact own RR read and original due/current fence are
            // required for positive output; displacement never retries.
            let shared = services
                .auction
                .lock()
                .map_err(|_| io::Error::other("shared auction cache"))?;
            let pending = services
                .pending_mail_headers
                .lock()
                .map_err(|_| io::Error::other("mail header cache"))?;
            if !pending.is_empty()
                || shared.as_ref() != Some(known.saved())
                || read_own(session, services, &identity).as_ref() != Some(known.fresh())
                || !fence.current(session, services, state)?
            {
                return Ok(true);
            }
            let packets = pixel_daily_side_claim::positive_packets(
                known.expected(),
                known.fresh().row(),
                known.expected().created(),
            )
            .map_err(super::db)?;
            drop(pending);
            drop(shared);
            if fence.current(session, services, state)? {
                write_packets(writer, packets)?;
            }
            return Ok(true);
        }
    }
    // Initial only or exact already-claimed canonical own refusal. An
    // earned but unclaimed prior without the actual witness never grants
    // and never fabricates an unqualified source result.
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(false);
    }
    let Some(fresh) = read_own(session, services, &identity) else {
        return Ok(false);
    };
    if !cache_equal(fresh.document(), &shared) {
        return Ok(false);
    }
    let Some(packets) = pixel_daily_side_claim::refusal_packets(
        fresh.document(),
        fresh.row(),
        identity.day,
        now_seconds(services)?,
        initial.kind == Kind::Active,
        body,
    )
    .map_err(super::db)?
    else {
        return Ok(false);
    };
    if read_own(session, services, &identity).as_ref() != Some(&fresh)
        || current_daily_identity(session, services, state, &initial)?.as_ref() != Some(&identity)
    {
        return Ok(false);
    }
    drop(pending);
    drop(shared);
    if current_daily_identity(session, services, state, &initial)?.as_ref() == Some(&identity) {
        write_packets(writer, packets)?;
    }
    Ok(true)
}
// Compile-only type link. This exercises no constructor, SQL, clock,
// network, current-owner witness, data mutation, or packet publication.
// The test module is absent from ordinary binaries.
#[cfg(test)]
mod compile_links {
    use super::*;
    use crate::store::NativeMysqlStore;

    #[test]
    fn private_daily_claim_types_link_without_minting_authority() {
        let _ = std::hint::black_box((
            remember_after_published_first_entry,
            DailyClaimWitness::matches_observed,
            DailyClaimWitness::seal,
            NativeMysqlStore::commit_pixel_daily_claim_current,
            KnownDailyClaim::expected,
            pixel_daily_side_claim::ExpectedDailyClaim::panel,
            pixel_daily_side_claim::refusal_packets,
            pixel_daily_side_claim::positive_packets,
        ));
    }
}
