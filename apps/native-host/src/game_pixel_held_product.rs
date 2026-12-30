//! A093 exact current-own first held recipe and read-only fresh display.
//! Only source #594 fixed recipe500×1 and subsequent insufficient10;
//! no generic writer, sales, visitor/reward, or fresh production authority.
use super::*;
use crate::pixel_free_shop_model as expected;
use sha2::{Digest, Sha256};

const REQUEST: [i32; 4] = [601, 11, 500, 1];
const LIMIT: usize = 33_554_432;

pub(crate) struct ProductFingerprint {
    pub(crate) length: u64,
    pub(crate) sha256: String,
}

fn fingerprint(raw: &str) -> Result<ProductFingerprint, StoreError> {
    if raw.len() > LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok(ProductFingerprint {
        length: u64::try_from(raw.len()).map_err(|_| StoreError::InvalidRecord)?,
        sha256: format!("{:x}", Sha256::digest(raw.as_bytes())),
    })
}

// No raw account/role/world data in the SQL proposal. All identity and
// fingerprints derive only from the unforgeable actual placed witness.
pub(crate) struct ProductSqlPrior {
    pub(crate) owner: String,
    pub(crate) role: u16,
    pub(crate) name: String,
    pub(crate) account_ordinal: i64,
    pub(crate) world_revision: i64,
    pub(crate) document_revision: i64,
    pub(crate) world: ProductFingerprint,
    pub(crate) character: ProductFingerprint,
    pub(crate) document: ProductFingerprint,
}

// This separate typed marker is to be captured only immediately after
// the genuine known A092 commit and both source packets were written.
// Never restore/capture on current request, archive, or fresh selection.
pub(in crate::game::pixel_entry_delivery) struct ProductAccountObservation {
    identity: Identity,
    profile: ExactProfile,
    document_revision: i64,
    document_sha256: String,
    ordinal: i64,
}

pub(in crate::game::pixel_entry_delivery) fn remember_after_actual_placement(
    session: &Session,
    services: &Services,
    state: &State,
) -> io::Result<Option<ProductAccountObservation>> {
    let Some(placed) = state.placed_live.as_ref() else {
        return Ok(None);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    let Some(document) = placed.document.document.as_ref() else {
        return Ok(None);
    };
    let before_due = || {
        !state.visitor_due_unverified
            && state.market.as_ref().is_some_and(|(identity, due)| {
                identity == &placed.identity && now_seconds(services).is_ok_and(|now| now < *due)
            })
    };
    if placed.profile.kind != Kind::Active
        || !before_due()
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
        || core_shop::reopened_placed_view(&placed.document, &row.account_id, placed.identity.day)
            .map_err(db)?
            .is_none()
        || !services
            .store
            .matches_placed_product_prior(&placed.snapshot, &placed.document)
            .map_err(db)?
    {
        return Ok(None);
    }
    let Some(ordinal) = services
        .store
        .held_product_account_ordinal(&row.account_id)
        .map_err(db)?
    else {
        return Ok(None);
    };
    if !before_due()
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
        || !services
            .store
            .matches_placed_product_prior(&placed.snapshot, &placed.document)
            .map_err(db)?
    {
        return Ok(None);
    }
    Ok(Some(ProductAccountObservation {
        identity: placed.identity.clone(),
        profile: placed.profile.clone(),
        document_revision: placed.document.revision,
        document_sha256: fingerprint(&crate::source_state_json::state(document).map_err(db)?)
            .map_err(db)?
            .sha256,
        ordinal,
    }))
}

// Construction remains private to this exact orchestrator. A future
// crate-private re-export to the dedicated store is needed only when
// registering this module. No Clone, arbitrary payload, or generic hook.
pub(crate) struct ProductCommitProposal<'a> {
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    placed: &'a PlacedLive,
    prior: ProductSqlPrior,
    expected: expected::ExpectedHeldProduct,
    next_revision: i64,
}

impl ProductCommitProposal<'_> {
    pub(crate) fn prior(&self) -> &ProductSqlPrior {
        &self.prior
    }

    // Only the exact independently derived canonical own next document.
    pub(crate) fn next_payload(&self) -> Result<String, StoreError> {
        let payload = crate::source_state_json::state(&self.expected.document_after)?;
        if payload.len() > LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        Ok(payload)
    }

    pub(crate) fn next_revision(&self) -> i64 {
        self.next_revision
    }

    // Typed same-session guard, not a caller-supplied callback. Store
    // invokes again after all own rows are locked, immediately pre-UPDATE.
    pub(crate) fn verify_current_before_write(&self) -> Result<bool, StoreError> {
        let Some(row) = self.session.selected.as_ref() else {
            return Ok(false);
        };
        let before_due = !self.state.visitor_due_unverified
            && self.state.market.as_ref().is_some_and(|(identity, due)| {
                identity == &self.placed.identity
                    && now_seconds(self.services).is_ok_and(|now| now < *due)
            });
        Ok(self.placed.profile.kind == Kind::Active
            && row.account_id == self.prior.owner
            && row.id == self.prior.role
            && self
                .state
                .placed_live
                .as_ref()
                .is_some_and(|actual| std::ptr::eq(actual, self.placed))
            && before_due
            && current(
                self.session,
                self.services,
                &self.placed.profile,
                row,
                &self.placed.identity,
                false,
            )
            .map_err(|_| StoreError::Unavailable)?)
    }
}

pub(in crate::game::pixel_entry_delivery) struct ProducedLive {
    identity: Identity,
    profile: ExactProfile,
    prior: ProductSqlPrior,
    saved: JourneyDocument,
    hash: ProductFingerprint,
}
impl ProducedLive {
    pub(in crate::game::pixel_entry_delivery) fn matches_observed(
        &self,
        observed: Option<&ExactProfile>,
    ) -> bool {
        observed == Some(&self.profile)
    }
}
impl ProductAccountObservation {
    pub(in crate::game::pixel_entry_delivery) fn matches_observed(
        &self,
        observed: Option<&ExactProfile>,
    ) -> bool {
        observed == Some(&self.profile)
    }
}

// Exact current A092 marker; known commit alone updates cache, both
// actual source packets plus fresh current check mint denial-only state.
pub(in crate::game::pixel_entry_delivery) fn apply_held_product(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    account_observation: ProductAccountObservation,
    body: &[u8],
) -> io::Result<bool> {
    if body.len() != REQUEST.len() * 4
        || !body
            .chunks_exact(4)
            .zip(REQUEST)
            .all(|(a, b)| a == b.to_le_bytes())
    {
        return Ok(false);
    }
    if state.placed_live.is_none() {
        return Ok(false);
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let Some(placed) = state.placed_live.as_ref() else {
        return Ok(true);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(true);
    };
    if !pending.is_empty()
        || shared.as_ref() != Some(&placed.document)
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
    {
        return Ok(true);
    }
    let Some(predicted) = expected::expected_source_product(
        &placed.document,
        &row.account_id,
        placed.identity.day,
        body,
    )
    .map_err(db)?
    else {
        return Ok(true);
    };
    let [physical] = placed.snapshot.characters.as_slice() else {
        return Ok(true);
    };
    let Some(document) = placed.document.document.as_ref() else {
        return Ok(true);
    };
    let Some(next_revision) = placed
        .document
        .revision
        .checked_add(1)
        .filter(|rev| *rev > 0)
    else {
        return Ok(true);
    };
    if placed.snapshot.revision <= 0
        || placed.document.revision <= 0
        || placed.snapshot.account.id != row.account_id
        || physical.account_id != row.account_id
        || physical.id != row.id
        || physical.slot != 0
    {
        return Ok(true);
    }
    let document_fingerprint =
        fingerprint(&crate::source_state_json::state(document).map_err(db)?).map_err(db)?;
    if account_observation.identity != placed.identity
        || account_observation.profile != placed.profile
        || account_observation.document_revision != placed.document.revision
        || account_observation.document_sha256 != document_fingerprint.sha256
        || account_observation.ordinal < 0
    {
        return Ok(true);
    }
    let prior = ProductSqlPrior {
        owner: row.account_id.clone(),
        role: row.id,
        name: physical.name.clone(),
        account_ordinal: account_observation.ordinal,
        world_revision: placed.snapshot.revision,
        document_revision: placed.document.revision,
        world: fingerprint(&placed.snapshot.globals.to_string()).map_err(db)?,
        character: fingerprint(
            &serde_json::to_string(physical).map_err(|_| db(StoreError::InvalidRecord))?,
        )
        .map_err(db)?,
        document: document_fingerprint,
    };
    let proposal = ProductCommitProposal {
        session,
        services,
        state,
        placed,
        prior,
        expected: predicted,
        next_revision,
    };
    if !proposal.verify_current_before_write().map_err(db)? {
        return Ok(true);
    }
    let result = services.store.commit_held_product_current(&proposal);
    // Adopt the known durable image regardless of later packet eligibility.
    // Consume the proof on every attempted store result, no retry.
    let known = match result {
        Ok(()) => {
            let saved = JourneyDocument {
                revision: proposal.next_revision,
                document: Some(proposal.expected.document_after.clone()),
            };
            *shared = Some(saved.clone());
            let identity = proposal.placed.identity.clone();
            let profile = proposal.placed.profile.clone();
            let ProductCommitProposal {
                prior, expected, ..
            } = proposal;
            // Retire prior before any fallible post-commit check or packet.
            state.placed_live = None;
            let hash = fingerprint(
                &crate::source_state_json::state(&expected.document_after).map_err(db)?,
            )
            .map_err(db)?;
            let current_ok = current(session, services, &profile, row, &identity, false)?
                && services
                    .store
                    .matches_held_product_known(&prior, saved.revision, &hash)
                    .unwrap_or(false)
                && current(session, services, &profile, row, &identity, false)?;
            if current_ok {
                panel(writer, &expected.panel_after)?;
                writer.write_packet(
                    MessageKey {
                        class: 1,
                        opcode: 681,
                    },
                    &expected.ack,
                    false,
                )?;
                state.produced_live = Some(ProducedLive {
                    identity,
                    profile,
                    prior,
                    saved,
                    hash,
                });
            }
            Ok(true)
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            drop(proposal);
            state.placed_live = None;
            Err(db(StoreError::CommitOutcomeUnknown))
        }
        Err(_) => {
            drop(proposal);
            state.placed_live = None;
            Ok(true)
        }
    };
    drop(pending);
    drop(shared);
    known
}

pub(in crate::game::pixel_entry_delivery) fn refuse_insufficient(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    if !expected::insufficient_product_request(body) {
        return Ok(false);
    }
    let Some(produced) = state.produced_live.as_ref() else {
        return Ok(false);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(true);
    };
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let before_due = || {
        !state.visitor_due_unverified
            && state.market.as_ref().is_some_and(|(identity, due)| {
                identity == &produced.identity && now_seconds(services).is_ok_and(|now| now < *due)
            })
    };
    if !pending.is_empty()
        || shared.as_ref() != Some(&produced.saved)
        || !before_due()
        || !current(
            session,
            services,
            &produced.profile,
            row,
            &produced.identity,
            false,
        )?
        || !services
            .store
            .matches_held_product_known(&produced.prior, produced.saved.revision, &produced.hash)
            .unwrap_or(false)
        || !before_due()
        || !current(
            session,
            services,
            &produced.profile,
            row,
            &produced.identity,
            false,
        )?
    {
        return Ok(true);
    }
    let mut ack = vec![0; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..19].copy_from_slice(body);
    writer.write_packet(
        MessageKey {
            class: 1,
            opcode: 681,
        },
        &ack,
        false,
    )?;
    Ok(true)
}

// Only genuine fresh-C1 and completed first-C4 proof (same existing
// selection identity/snapshot). Canonical V3 cache and SQL fingerprints
// must match; no new ready, product, visitor or balance authority.
pub(in crate::game::pixel_entry_delivery) struct FreshProductSelection<'a> {
    pub(in crate::game::pixel_entry_delivery) captured: &'a ExactProfile,
    pub(in crate::game::pixel_entry_delivery) identity: &'a Identity,
    pub(in crate::game::pixel_entry_delivery) row: &'a CharacterRecord,
    pub(in crate::game::pixel_entry_delivery) snapshot: &'a NativeAccountSnapshot,
}

pub(in crate::game::pixel_entry_delivery) fn publish_fresh_product_view(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    fresh: &FreshConnection,
    selected: FreshProductSelection<'_>,
) -> io::Result<bool> {
    let FreshProductSelection {
        captured,
        identity,
        row,
        snapshot,
    } = selected;
    if fresh.peer != session.peer
        || !Arc::ptr_eq(&fresh.endpoint, &session.endpoint)
        || session.account.as_deref() != Some(fresh.account.as_str())
        || row.account_id != fresh.account
        || captured.kind != Kind::Active
        || !current(session, services, captured, row, identity, true)?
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
    let Some(saved) = shared.as_ref() else {
        return Ok(false);
    };
    let Some(body) =
        expected::reopened_product_view(saved, &row.account_id, identity.day).map_err(db)?
    else {
        return Ok(false);
    };
    if !pending.is_empty()
        || !services
            .store
            .matches_placed_product_prior(snapshot, saved)
            .unwrap_or(false)
        || !current(session, services, captured, row, identity, true)?
    {
        return Ok(false);
    }
    panel(writer, &body)?;
    Ok(true)
}
