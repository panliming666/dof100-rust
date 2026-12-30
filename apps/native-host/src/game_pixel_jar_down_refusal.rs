//! A099/A101 exact source-tested own missing jar/no-active-trip refusals.
//! Fixed original #693 and #696. Only exact two C681 requests, real
//! current closed ready or genuine A091 first-entry publication and
//! current pre-visitor deadline. No mutation, grant, RNG, injury, recovery,
//! item/reward or generic route. Detached until reviewed and registered.
use super::*;
use crate::pixel_jar_down_refusal as expected;

pub(in crate::game::pixel_entry_delivery) fn try_jar_down_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    if expected::exact_request(body).is_none() {
        return Ok(false);
    }
    let Some(initial) = profile(services)? else {
        return Ok(false);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Some(binding) = owner_binding(session, services, false)? else {
        return Ok(false);
    };
    let identity = Identity {
        binding,
        day: day(now_seconds(services)?)?,
    };
    if state.closed_ready.as_ref() != Some(&identity)
        || !current(session, services, &initial, row, &identity, false)?
    {
        return Ok(false);
    }
    let active = initial.kind == Kind::Active;
    let ready_scope = || {
        if !active {
            return !state.active_seen;
        }
        state.active_seen
            && !state.visitor_due_unverified
            && state
                .shown
                .as_ref()
                .is_some_and(|s| s.identity == identity && s.profile == initial)
            && state.market.as_ref().is_some_and(|(owner, due)| {
                owner == &identity
                    && now_seconds(services).is_ok_and(|now| {
                        due.checked_sub(10).is_some_and(|start| now >= start) && now < *due
                    })
            })
    };
    if !ready_scope() {
        return Ok(false);
    }
    let absent = JourneyDocument {
        revision: 0,
        document: None,
    };
    // Existing command gate already acquired by actual caller. As A097,
    // keep the current own shared cache and header lock while comparing
    // the two exact bounded SQL snapshots and sending the fixed denial.
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("jar/down auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("jar/down mail header cache"))?;
    if !pending.is_empty() || !ready_scope() {
        return Ok(false);
    }
    let (prior, document) = if active {
        let Some(witness) = state.first_dispatch.as_ref() else {
            return Ok(false);
        };
        if witness.identity != identity
            || witness.profile != initial
            || shared.as_ref() != Some(&witness.committed)
        {
            return Ok(false);
        }
        // Borrow actual A091 source pair, neither consuming nor creating
        // existing dispatch/production/visitor capability.
        (&witness.physical, &witness.committed)
    } else {
        let Some(snapshot) = session.owner_snapshot.as_ref() else {
            return Ok(false);
        };
        let current_doc = match shared.as_ref() {
            None => &absent,
            Some(doc)
                if doc.revision == 0
                    && doc
                        .document
                        .as_ref()
                        .is_none_or(|v| v == &crate::mailbox::default_document()) =>
            {
                &absent
            }
            Some(doc) => doc,
        };
        (snapshot, current_doc)
    };
    if !optional_read_scope(
        Some(prior),
        row,
        &identity.binding.account,
        identity.binding.character,
    )
    .map_err(db)?
        || !current(session, services, &initial, row, &identity, false)?
    {
        return Ok(false);
    }
    let Some(packet) =
        expected::refusal_packet(document, row, identity.day, active, body).map_err(db)?
    else {
        return Ok(false);
    };
    // Reuse A097's existing read-only exact bounded world/own role/doc
    // digest comparison, never a new broad reader. Independently check
    // the same typed current indexed own account ordinal twice using
    // existing A093 helper, no raw/credential-derived account value.
    let Some(ordinal) = services
        .store
        .held_product_account_ordinal(&identity.binding.account)
        .map_err(db)?
    else {
        return Ok(false);
    };
    if !services
        .store
        .matches_boss_refusal_prior(prior, document)
        .map_err(db)?
        || !ready_scope()
        || !current(session, services, &initial, row, &identity, false)?
        || services
            .store
            .held_product_account_ordinal(&identity.binding.account)
            .map_err(db)?
            != Some(ordinal)
        || !services
            .store
            .matches_boss_refusal_prior(prior, document)
            .map_err(db)?
        || !ready_scope()
        || !current(session, services, &initial, row, &identity, false)?
    {
        return Ok(false);
    }
    // Single original source Fail19 echo only: no panel/feedback/new
    // state, and no retry or arbitrary C681 fall-through authority.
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
