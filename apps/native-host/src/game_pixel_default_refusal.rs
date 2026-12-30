//! Detached A092/A093 bridge child of game_pixel_entry. No route,
//! registration or authorization is created here. Only source exact
//! current-owned Version1 refusal packets; never a write or timer action.
use super::{
    ExactProfile, Identity, Kind, Services, Session, State, cache_equal, checked_optional_snapshot,
    current, day, dispatch_delivery, now_seconds, owner_binding, profile, same_physical,
};
use crate::{
    online_delivery::{PeerEndpoint, SharedWriter},
    pixel_default_refusal,
    store::{JourneyDocument, NativeAccountSnapshot},
};
use dof100_wire::MessageKey;
use std::{io, sync::Arc};

/// Separate read-only fresh observation; never feeds the existing A095
/// dispatch/next-entry authority. Mint only after real successful C1 ACK.
pub(super) struct PendingFresh {
    peer: u32,
    endpoint: Arc<PeerEndpoint>,
    owner: String,
}
struct FreshShown {
    identity: Identity,
    profile: ExactProfile,
    snapshot: NativeAccountSnapshot,
    document: JourneyDocument,
    ready: bool,
    gear_clock: Option<(i64, i64)>,
    gear_ready: bool,
}
#[derive(Default)]
pub(super) struct RefusalState {
    auth_seen: bool,
    pending: Option<PendingFresh>,
    shown: Option<FreshShown>,
}
impl RefusalState {
    /// Future call only after actual existing one-use normal C1 succeeded.
    pub(super) fn authenticated(&mut self, session: &Session) {
        if self.auth_seen {
            return;
        }
        self.auth_seen = true;
        if session.selected.is_some()
            || session.verified_mac.is_none()
            || session.channel_reconnect
            || session.rejected
        {
            return;
        }
        let Some(owner) = session.account.as_ref().filter(|a| !a.is_empty()) else {
            return;
        };
        self.pending = Some(PendingFresh {
            peer: session.peer,
            endpoint: session.endpoint.clone(),
            owner: owner.clone(),
        });
    }
    /// Genuine successful completed C4 only; consume first auth even if
    /// unsupported. Failed selection must not mint or refresh markers.
    pub(super) fn completed_selection(&mut self) -> Option<PendingFresh> {
        self.shown = None;
        self.pending.take()
    }
    /// C3/C7/retirement. Do not mint a new auth on same connection.
    pub(super) fn retire(&mut self) {
        self.pending = None;
        self.shown = None;
    }
    pub(super) fn observe_profile(&mut self, observed: Option<&ExactProfile>) {
        if observed.is_none() {
            self.retire();
            return;
        }
        if self
            .shown
            .as_ref()
            .is_some_and(|p| Some(&p.profile) != observed)
        {
            self.shown = None
        }
    }
}

/// Future call only after actual successful ordinary active C4 publication
/// has written the exact own N1940. The existing canonical projection (not
/// an imported source receipt) is verified again. No packet generated here.
pub(super) struct PublishedDefaultView<'a> {
    pub(super) profile: &'a ExactProfile,
    pub(super) identity: &'a Identity,
    pub(super) snapshot: &'a NativeAccountSnapshot,
    pub(super) document: &'a JourneyDocument,
    pub(super) body: &'a [u8],
}
pub(super) fn remember_fresh_default_view(
    state: &mut RefusalState,
    fresh: PendingFresh,
    session: &Session,
    services: &Services,
    published: PublishedDefaultView<'_>,
) -> io::Result<()> {
    let PublishedDefaultView {
        profile: initial,
        identity,
        snapshot,
        document: saved,
        body: actual_body,
    } = published;
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    if initial.kind != Kind::Active
        || fresh.peer != session.peer
        || !Arc::ptr_eq(&fresh.endpoint, &session.endpoint)
        || fresh.owner != row.account_id
        || identity.binding.account != row.account_id
        || identity.binding.character != row.id
        || !current(session, services, initial, row, identity, true)?
        || pixel_default_refusal::default_entered_view(saved, &row.account_id, identity.day)
            .ok()
            .flatten()
            .as_deref()
            != Some(actual_body)
    {
        return Ok(());
    }
    let gear_clock = session
        .town_login_ready_since
        .filter(|tick| *tick >= 0)
        .zip(now_seconds(services).ok())
        .filter(|_| current(session, services, initial, row, identity, true).ok() == Some(true));
    state.shown = Some(FreshShown {
        identity: identity.clone(),
        profile: initial.clone(),
        snapshot: snapshot.clone(),
        document: saved.clone(),
        ready: false,
        gear_clock,
        gear_ready: false,
    });
    Ok(())
}

/// Future call only after real successful C1715 existing readiness path,
/// not C4, a test flag, or generic profile observation. A second ready
/// doesn't invent authority; current owner and stored image revalidated.
pub(super) fn observe_actual_ready(
    state: &mut RefusalState,
    session: &Session,
    services: &Services,
    exact_ready: bool,
) -> io::Result<()> {
    let Some(shown) = state.shown.as_ref() else {
        return Ok(());
    };
    let Some(row) = session.selected.as_ref() else {
        state.shown = None;
        return Ok(());
    };
    let valid = current(
        session,
        services,
        &shown.profile,
        row,
        &shown.identity,
        false,
    )? && services.store.load_journey_document().ok().as_ref() == Some(&shown.document)
        && checked_optional_snapshot(session, services, row, &shown.identity.binding)
            .ok()
            .flatten()
            .is_some_and(|fresh| same_physical(&fresh, &shown.snapshot));
    if let Some(shown) = state.shown.as_mut().filter(|_| valid) {
        shown.ready = true;
        shown.gear_ready |= exact_ready;
    } else {
        state.shown = None
    }
    Ok(())
}

/// Only exact refused requests for the two genuine prior scopes. Existing
/// first-entry observation is borrowed for read-only checks; no consumption,
/// mutation, timer change or broad unsupported-route handling. Fresh C4 proof
/// is separate, actual read-only publication and ready on genuine new auth.
pub(super) fn try_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    pixel: &State,
    refusal: &RefusalState,
    body: &[u8],
) -> io::Result<bool> {
    if !pixel_default_refusal::exact_request(body)
        || pixel.visitor_due_unverified
        || (pixel.first_dispatch.is_none()
            && !refusal.shown.as_ref().is_some_and(|view| view.ready))
    {
        return Ok(false);
    }
    let Some(initial) = profile(services)? else {
        return Ok(false);
    };
    if initial.kind != Kind::Active {
        return Ok(false);
    }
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
    if !current(session, services, &initial, row, &identity, false)? {
        return Ok(false);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction read"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header read"))?;
    if !pending.is_empty() {
        return Ok(false);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(false);
    };
    if !cache_equal(&saved, &shared) {
        return Ok(false);
    }
    let Ok(Some(snapshot)) = checked_optional_snapshot(session, services, row, &identity.binding)
    else {
        return Ok(false);
    };
    let fresh_ok = refusal.shown.as_ref().is_some_and(|shown| {
        shown.ready
            && shown.identity == identity
            && shown.profile == initial
            && shown.document == saved
            && same_physical(&shown.snapshot, &snapshot)
            && pixel.active_selection.as_ref() == Some(&identity)
            && pixel.market.is_none()
    });
    let first_ok = if let Some(prior) = pixel.first_dispatch.as_ref() {
        prior.matches_observed(Some(&initial))
            && dispatch_delivery::verify_current_first_receipt(
                session, services, pixel, prior, &shared, &pending,
            )
            .ok()
            .flatten()
            .is_some_and(|proof| {
                proof.owner() == row.account_id
                    && proof.role() == row.id
                    && proof.day() == identity.day
                    && proof.document() == &saved
                    && same_physical(proof.snapshot(), &snapshot)
            })
    } else {
        false
    };
    if !first_ok && !fresh_ok {
        return Ok(false);
    }
    let Ok(Some(packet)) =
        pixel_default_refusal::refused(body, &saved, &row.account_id, identity.day)
    else {
        return Ok(false);
    };
    let Ok(Some(fresh)) = checked_optional_snapshot(session, services, row, &identity.binding)
    else {
        return Ok(false);
    };
    if !same_physical(&snapshot, &fresh)
        || services.store.load_journey_document().ok().as_ref() != Some(&saved)
        || !current(session, services, &initial, row, &identity, false)?
        || (first_ok
            && !pixel.market.as_ref().is_some_and(|(owner, due)| {
                owner == &identity && now_seconds(services).is_ok_and(|now| now < *due)
            }))
    {
        return Ok(false);
    }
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

// A098: exact source-proven current own fixed refusal requests only.
fn gear_window(services: &Services, tick: i64, wall: i64) -> bool {
    tick >= 0
        && services
            .clock
            .monotonic_millis()
            .ok()
            .and_then(|n| n.checked_sub(tick))
            .is_some_and(|d| (0..8000).contains(&d))
        && now_seconds(services)
            .ok()
            .and_then(|n| n.checked_sub(wall))
            .is_some_and(|d| (0..8).contains(&d))
}
pub(super) fn try_gear_point_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    pixel: &State,
    body: &[u8],
) -> io::Result<bool> {
    use crate::pixel_gear_point_refusal as expected;
    if expected::exact_request(body).is_none() || pixel.visitor_due_unverified {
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
    if !current(session, services, &initial, row, &identity, false)? {
        return Ok(false);
    }
    let active = initial.kind == Kind::Active;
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
    if !pending.is_empty() {
        return Ok(false);
    }
    let (prior, document, clock) = if !active {
        if pixel.closed_ready.as_ref() != Some(&identity)
            || pixel.active_seen
            || pixel.market.is_some()
        {
            return Ok(false);
        }
        let Some(snapshot) = session.owner_snapshot.as_ref() else {
            return Ok(false);
        };
        let document = match shared.as_ref() {
            None => &absent,
            Some(d)
                if d.revision == 0
                    && d.document
                        .as_ref()
                        .is_none_or(|v| v == &crate::mailbox::default_document()) =>
            {
                &absent
            }
            Some(d) => d,
        };
        (snapshot, document, None)
    } else if let Some(first) = pixel.first_dispatch.as_ref() {
        if pixel.closed_ready.as_ref() != Some(&identity)
            || !pixel.active_seen
            || !pixel
                .shown
                .as_ref()
                .is_some_and(|s| s.identity == identity && s.profile == initial)
        {
            return Ok(false);
        }
        let Some((prior, doc)) = first.gear_refusal_prior(&identity, &initial) else {
            return Ok(false);
        };
        let Some((owner, due)) = pixel.market.as_ref() else {
            return Ok(false);
        };
        if owner != &identity {
            return Ok(false);
        }
        let Some(tick) = pixel.manual_entry_tick else {
            return Ok(false);
        };
        let Some(wall) = due.checked_sub(10) else {
            return Ok(false);
        };
        if shared.as_ref() != Some(doc) || !gear_window(services, tick, wall) {
            return Ok(false);
        }
        (prior, doc, Some((tick, wall)))
    } else {
        let Some(fresh) = pixel.default_refusal.shown.as_ref() else {
            return Ok(false);
        };
        if !fresh.ready
            || !fresh.gear_ready
            || fresh.identity != identity
            || fresh.profile != initial
            || pixel.active_selection.as_ref() != Some(&identity)
            || !pixel.active_seen
            || pixel.market.is_some()
            || shared.as_ref() != Some(&fresh.document)
        {
            return Ok(false);
        }
        let Some((tick, wall)) = fresh.gear_clock else {
            return Ok(false);
        };
        if !gear_window(services, tick, wall) {
            return Ok(false);
        }
        (&fresh.snapshot, &fresh.document, Some((tick, wall)))
    };
    if !super::optional_read_scope(
        Some(prior),
        row,
        &identity.binding.account,
        identity.binding.character,
    )
    .map_err(super::db)?
    {
        return Ok(false);
    }
    let Some(packet) =
        expected::refusal_packet(document, row, identity.day, active, body).map_err(super::db)?
    else {
        return Ok(false);
    };
    let Some(ordinal) = services
        .store
        .held_product_account_ordinal(&identity.binding.account)
        .map_err(super::db)?
    else {
        return Ok(false);
    };
    let valid = || -> io::Result<bool> {
        Ok(
            clock.is_none_or(|(tick, wall)| gear_window(services, tick, wall))
                && current(session, services, &initial, row, &identity, false)?,
        )
    };
    if !services
        .store
        .matches_boss_refusal_prior(prior, document)
        .map_err(super::db)?
        || !valid()?
        || services
            .store
            .held_product_account_ordinal(&identity.binding.account)
            .map_err(super::db)?
            != Some(ordinal)
        || !services
            .store
            .matches_boss_refusal_prior(prior, document)
            .map_err(super::db)?
        || !valid()?
    {
        return Ok(false);
    }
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
