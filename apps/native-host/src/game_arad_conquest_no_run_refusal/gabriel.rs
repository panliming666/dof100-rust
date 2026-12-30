//! Detached F187 child of exact current-own conquest refusal bridge.
//! Future registration only after actual F189 scope is proven. Reuses the
//! same private current owner/profile/fresh indexed read, never creates a
//! permission to buy, open, encounter, draw RNG, spend or award.
use super::{Services, Session, SharedWriter, fresh_owner, identity, now, profile, still_current};
use crate::arad_gabriel_closed_refusal;
use dof100_wire::MessageKey;
use std::io;

pub(super) fn try_closed_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    op: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !arad_gabriel_closed_refusal::exact_request(op, body) {
        return Ok(false);
    }
    let Some(initial) = profile(services) else {
        return Ok(false);
    };
    let Some(expected) = identity(session, services) else {
        return Ok(false);
    };
    let Some(saved) = fresh_owner(session, services, &expected) else {
        return Ok(false);
    };
    if !still_current(session, services, &initial, &expected) {
        return Ok(false);
    }
    let Some(at) = now(services) else {
        return Ok(false);
    };
    let Ok(Some(_)) = arad_gabriel_closed_refusal::plan_closed_refusal(
        &saved.row,
        &saved.adventure,
        op,
        body,
        at,
    ) else {
        return Ok(false);
    };
    let Some(fresh) = fresh_owner(session, services, &expected) else {
        return Ok(false);
    };
    if fresh != saved || !still_current(session, services, &initial, &expected) {
        return Ok(false);
    }
    let Some(at) = now(services) else {
        return Ok(false);
    };
    // Replan exact closed shape with fresh real source day after blocking
    // reads. No cached offer and no mutation of Gabriel or Adventure.
    let Ok(Some(packets)) = arad_gabriel_closed_refusal::plan_closed_refusal(
        &fresh.row,
        &fresh.adventure,
        op,
        body,
        at,
    ) else {
        return Ok(false);
    };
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
