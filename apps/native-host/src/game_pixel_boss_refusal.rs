//! A097 exact current-owner source first boss unqualified refusals.
//! Under existing real command/cache locks, only the exact closed or
//! active prior source denial sequence. No mutation, marker mint,
//! entitlement, other tab or generic C680.
use super::*;
use crate::pixel_boss_refusal as expected;

pub(in crate::game::pixel_entry_delivery) fn try_boss_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    body: &[u8],
) -> io::Result<bool> {
    if !expected::exact_request(body) {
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
                owner == &identity && now_seconds(services).is_ok_and(|now| now < *due)
            })
    };
    if !ready_scope() {
        return Ok(false);
    }
    let absent = JourneyDocument {
        revision: 0,
        document: None,
    };
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() || !ready_scope() {
        return Ok(false);
    }
    let (prior, document) = if active {
        // Exact actual current A091 publication only. Borrow without
        // consuming/creating any dispatch or other mutation capability.
        let Some(witness) = state.first_dispatch.as_ref() else {
            return Ok(false);
        };
        if witness.identity != identity
            || witness.profile != initial
            || shared.as_ref() != Some(&witness.committed)
        {
            return Ok(false);
        }
        (&witness.physical, &witness.committed)
    } else {
        // Genuine actual completed current closed selection and ready;
        // existing cached own snapshot only, no new raw read. Cache
        // default rev0 is equivalent to absent only when SQL proves it.
        let Some(snapshot) = session.owner_snapshot.as_ref() else {
            return Ok(false);
        };
        let document = match shared.as_ref() {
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
        (snapshot, document)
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
    let Some(packets) =
        expected::refusal_packets(document, &row.account_id, identity.day, active, body)
            .map_err(db)?
    else {
        return Ok(false);
    };
    // Only SQL fingerprint/count response. Exact canonical expected
    // packet generation happens before any DB query, no raw/credentials.
    if !services
        .store
        .matches_boss_refusal_prior(prior, document)
        .map_err(db)?
        || !ready_scope()
        || !current(session, services, &initial, row, &identity, false)?
        || !services
            .store
            .matches_boss_refusal_prior(prior, document)
            .map_err(db)?
        || !ready_scope()
        || !current(session, services, &initial, row, &identity, false)?
    {
        return Ok(false);
    }
    // Actual unchanged current proof rechecked immediately before the
    // exact original ACK/optional panel/private feedback publication.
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
