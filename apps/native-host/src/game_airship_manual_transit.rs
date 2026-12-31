//! Exact retained same-day manual departure display only (A114).
//! Future child of the existing first navigation delivery. A verified
//! fresh successful C4 may read its current own Departed3 archive;
//! this never admits another navigation operation or advances a stage.
use super::*;
use crate::airship_first_fleet::navigation::manual_transit;

/// Only the already successful current fresh C4 postbinding path may call.
/// The caller must consume its actual one-use authenticated account marker,
/// verify the original class1 C4 shape, and pass the same pending owner's
/// captured profile and day. There is no active-pulse or action caller.
pub(in crate::game::airship_first_fleet_delivery) fn publish_manual_transit_readonly(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
    selected: &Selected,
) -> io::Result<bool> {
    let Some(prior) = selected.captured.prior.as_ref() else {
        return Ok(false);
    };
    if selected.id != identity.binding.character
        || selected.captured.profile != *profile
        || !selected.captured.trade_exact_selection
        || selected.trade_fresh_account.as_deref() != Some(identity.binding.account.as_str())
        || prior.account != identity.binding.account
        || prior.role != identity.binding.character
        || prior.day != identity.day
        || !formed_current(session, services, identity, profile, true)
    {
        return Ok(false);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(false);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(false);
    };
    let (Some(document), Some(row)) = (shared.as_ref(), session.selected.as_ref()) else {
        return Ok(false);
    };
    if !pending.is_empty() {
        return Ok(false);
    }
    let Some((current_binding, physical, _)) = owner(session, services, true) else {
        return Ok(false);
    };
    if current_binding != identity.binding
        || airship_first_fleet::prior_login_fact(&physical, identity.day) != Some(&prior.fact)
    {
        return Ok(false);
    }
    let Ok(now) = trusted_seconds(services) else {
        return Ok(false);
    };
    if day(now) != Some(identity.day) {
        return Ok(false);
    }
    let Some(body) = manual_transit::retained_manual_transit_body(row, document, now)
        .ok()
        .flatten()
    else {
        return Ok(false);
    };
    let Some(first) = read_exact(session, services, identity, document) else {
        return Ok(false);
    };
    if read_exact(session, services, identity, document).as_ref() != Some(&first)
        || !stable(session, services, profile, identity, &physical, true).unwrap_or(false)
        || !formed_current(session, services, identity, profile, true)
    {
        return Ok(false);
    }
    // This is only the original current owner full N2072 readback.
    // No NavigationPublished, write, pending sale or next-stage grant.
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2072,
        },
        &body,
        false,
    )?;
    Ok(true)
}
