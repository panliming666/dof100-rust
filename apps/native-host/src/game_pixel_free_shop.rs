//! A092 detached private runtime bridge for the exact source #664 first
//! owned free placement and fresh read-only placed-only Version2 display.
//! Future child of game_pixel_dispatch, not registered. No new storage
//! method, writer authority, other construction, production, reward or
//! visitor. All actual source/current owner proof remains opaque.
#[path = "game_pixel_held_product.rs"]
pub(in crate::game::pixel_entry_delivery) mod product_commit;
pub(crate) use product_commit::{ProductCommitProposal, ProductFingerprint, ProductSqlPrior};

use super::*;
use crate::pixel_entry::free_shop as core_shop;

// Only a known commit followed by both real source packets may mint this
// same-connection duplicate-denial witness. Never reconstructed from raw
// state. Future caller clears on invalid/changed profile and true C4/C3/C7.
pub(in crate::game::pixel_entry_delivery) struct PlacedLive {
    identity: Identity,
    profile: ExactProfile,
    snapshot: NativeAccountSnapshot,
    document: JourneyDocument,
}
impl PlacedLive {
    pub(in crate::game::pixel_entry_delivery) fn matches_observed(
        &self,
        observed: Option<&ExactProfile>,
    ) -> bool {
        observed == Some(&self.profile)
    }
}

// Exact source duplicate refusal, with the actual same owner and before
// the still-armed original market deadline. No extra writes or panels.
fn duplicate_live(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    placed: &PlacedLive,
    body: &[u8],
) -> io::Result<bool> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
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
                identity == &placed.identity && now_seconds(services).is_ok_and(|now| now < *due)
            })
    };
    if !pending.is_empty()
        || !before_due()
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
    {
        return Ok(false);
    }
    let Ok(Some(physical)) = checked_snapshot(session, services, row, &placed.identity.binding)
    else {
        return Ok(false);
    };
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(false);
    };
    if !same_physical(&physical, &placed.snapshot)
        || saved != placed.document
        || !cache_equal(&saved, &shared)
        || core_shop::reopened_placed_view(&saved, &row.account_id, placed.identity.day)
            .map_err(db)?
            .is_none()
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
    {
        return Ok(false);
    }
    let Ok(Some(fresh)) = checked_snapshot(session, services, row, &placed.identity.binding) else {
        return Ok(false);
    };
    if !same_physical(&physical, &fresh)
        || services.store.load_journey_document().ok().as_ref() != Some(&saved)
        || !before_due()
        || !current(
            session,
            services,
            &placed.profile,
            row,
            &placed.identity,
            false,
        )?
    {
        return Ok(false);
    }
    let packet = core_shop::exact_free_shop_refusal(body).map_err(db)?;
    writer.write_packet(
        MessageKey {
            class: packet.class,
            opcode: packet.opcode,
        },
        &packet.body,
        packet.compressed,
    )?;
    Ok(true)
}

// Future caller only for actual class1 exact request, with the placed
// marker taken temporarily from its separate state. Definite rollback
// returns the original prior receipt; unknown/stale results never mint
// a replacement. The old market is preserved (never rearmed/reset).
// Existing A095 dispatch and A094 due routes are not expanded.
pub(in crate::game::pixel_entry_delivery) fn apply_free_shop(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
    placed: &mut Option<PlacedLive>,
    body: &[u8],
) -> io::Result<bool> {
    if !core_shop::exact_free_shop_request(body) {
        return Ok(false);
    }
    if let Some(witness) = placed.take() {
        if duplicate_live(writer, session, services, state, &witness, body)? {
            *placed = Some(witness);
            return Ok(true);
        }
        return Ok(true);
    }
    let Some(prior) = state.first_dispatch.take() else {
        return Ok(false);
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
        return Ok(true);
    };
    let Some(plan) = core_shop::plan_free_shop(&proof, body).map_err(db)? else {
        return Ok(true);
    };
    let Some((owner, due)) = state.market.as_ref() else {
        return Ok(true);
    };
    if owner != &prior.identity {
        return Ok(true);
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
        CommitResult::Silent => {}
        CommitResult::DefiniteUnchanged => {
            // Native isolated confirmed rollback only; no fake original
            // source fault claim, no automatic retry.
            state.first_dispatch = Some(prior);
            let packet = core_shop::exact_free_shop_refusal(body).map_err(db)?;
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
        CommitResult::Committed(saved) => {
            // Existing commit helper adopted known durable owner document.
            // Old first-dispatch authority remains consumed. Never reset
            // any pending market obligation or mint visitor/production.
            if publish_committed(writer, session, services, &witness, &saved, &plan.packets)? {
                *placed = Some(PlacedLive {
                    identity: prior.identity.clone(),
                    profile: prior.profile.clone(),
                    snapshot: proof.snapshot().clone(),
                    document: saved,
                });
            }
        }
    }
    Ok(true)
}

// Fresh actual C1 and completed first C4 postbinding only, with current
// exact active isolated source profile. Borrow this genuine token; future
// caller consumes it regardless of the result and falls back to existing
// A095/default projection only if no exact placed image was recognized.
// Never returns a new ready, write or mutation capability.
pub(in crate::game::pixel_entry_delivery) fn publish_fresh_placed_view(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    fresh: &FreshConnection,
    captured_id: u16,
    captured: &ExactProfile,
) -> io::Result<bool> {
    if fresh.peer != session.peer
        || !Arc::ptr_eq(&fresh.endpoint, &session.endpoint)
        || session.account.as_deref() != Some(fresh.account.as_str())
        || captured.kind != Kind::Active
    {
        return Ok(false);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(false);
    };
    if row.id != captured_id || row.account_id != fresh.account {
        return Ok(false);
    }
    let Some(binding) = owner_binding(session, services, true)? else {
        return Ok(false);
    };
    let identity = Identity {
        binding,
        day: day(now_seconds(services)?)?,
    };
    if !current(session, services, captured, &row, &identity, true)? {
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
    // Establish the current indexed own-singleton optional read boundary
    // before any full document read, including unrelated active C4.
    let Some(snapshot) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(false);
    };
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(false);
    };
    if !cache_equal(&saved, &shared) {
        return Ok(false);
    }
    let Some(body) =
        core_shop::reopened_placed_view(&saved, &row.account_id, identity.day).map_err(db)?
    else {
        return Ok(false);
    };
    if !current(session, services, captured, &row, &identity, true)? {
        return Ok(false);
    }
    let Some(physical) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(false);
    };
    if !same_physical(&snapshot, &physical)
        || services.store.load_journey_document().ok().as_ref() != Some(&saved)
        || !current(session, services, captured, &row, &identity, true)?
    {
        return Ok(false);
    }
    visibility(writer, session, captured)?;
    if !current(session, services, captured, &row, &identity, true)? {
        return Ok(false);
    }
    panel(writer, &body)?;
    Ok(true)
}
