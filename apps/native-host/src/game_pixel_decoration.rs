//! Detached A100 exact paid decoration pair and fresh recovery.
//! #609 / #651 original actual source supports only these observed shapes.
//! Future hooks must bind real C1, C4, C1715 and successful entry publication.
//! Not registered; actual native pair tests are required before release.
use super::*;
use crate::pixel_entry::decoration as core;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Live { due: i64 },
    FreshPending,
    FreshReady,
}

struct Receipt {
    identity: Identity,
    profile: ExactProfile,
    physical: NativeAccountSnapshot,
    document: JourneyDocument,
    stage: core::Stage,
    origin: Origin,
}

pub(super) struct FreshAuth {
    peer: u32,
    endpoint: Arc<crate::online_delivery::PeerEndpoint>,
    owner: String,
}

#[derive(Default)]
pub(super) struct DecorationState {
    auth_observed: bool,
    fresh: Option<FreshAuth>,
    receipt: Option<Receipt>,
}
impl DecorationState {
    // Only actual successful C1 on the new connection, never C4/C7.
    pub(super) fn observe_authenticated(&mut self, session: &Session) {
        if self.auth_observed {
            return;
        }
        self.auth_observed = true;
        if session.selected.is_none()
            && session.verified_mac.is_some()
            && !session.channel_reconnect
            && !session.rejected
            && let Some(owner) = session.account.clone().filter(|v| !v.is_empty())
        {
            self.fresh = Some(FreshAuth {
                peer: session.peer,
                endpoint: session.endpoint.clone(),
                owner,
            });
        }
    }

    pub(super) fn completed_selection(&mut self) {
        // The actual new-auth token survives this first successful C4 reset;
        // previous selection write receipts never do.
        self.receipt = None;
    }

    pub(super) fn take_fresh(&mut self) -> Option<FreshAuth> {
        self.fresh.take()
    }

    pub(super) fn retire(&mut self) {
        self.fresh = None;
        self.receipt = None;
        // Real socket retirement/initialization, not another C4, resets auth_observed.
    }

    pub(super) fn observe_profile(&mut self, observed: Option<&ExactProfile>) {
        if self
            .receipt
            .as_ref()
            .is_some_and(|r| Some(&r.profile) != observed)
        {
            self.receipt = None;
        }
    }
}

// Called only after actual A091 first-entry successful commit and original
// packet publication. Never create an initial receipt from archive read.
pub(super) fn remember_published_first(
    extra: &mut DecorationState,
    pixel: &State,
    committed: &CommittedEntry,
) -> io::Result<()> {
    extra.receipt = None;
    extra.fresh = None;
    let Some(row) = committed.snapshot.characters.first() else {
        return Ok(());
    };
    let Some(raw) = committed.saved.document.as_ref() else {
        return Ok(());
    };
    let Some((identity, due)) = pixel.market.as_ref() else {
        return Ok(());
    };
    if committed.profile.kind != Kind::Active
        || identity != &committed.identity
        || pixel.visitor_due_unverified
        || committed.server_seconds >= *due
        || core::observe_exact_image(raw, &row.account_id, identity.day).map_err(db)?
            != Some(core::Stage::Initial)
    {
        return Ok(());
    }
    extra.receipt = Some(Receipt {
        identity: identity.clone(),
        profile: committed.profile.clone(),
        physical: committed.snapshot.clone(),
        document: committed.saved.clone(),
        stage: core::Stage::Initial,
        origin: Origin::Live { due: *due },
    });
    Ok(())
}

// Actual first successful C4, post binding, only within future separately
// guarded structural display scope. The genuine new auth marker is consumed.
// Read-only display of actually persisted placed/removed state, never initial.
pub(super) fn publish_fresh(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    pixel: &mut State,
    extra: &mut DecorationState,
    auth: FreshAuth,
    selection: (u16, &ExactProfile),
) -> io::Result<bool> {
    let (captured_id, captured) = selection;
    extra.receipt = None;
    let Some(row) = session.selected.clone() else {
        return Ok(false);
    };
    if auth.peer != session.peer
        || !Arc::ptr_eq(&auth.endpoint, &session.endpoint)
        || session.account.as_deref() != Some(auth.owner.as_str())
        || row.account_id != auth.owner
        || row.id != captured_id
        || captured.kind != Kind::Active
    {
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
    let Some(snapshot) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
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
    if !pending.is_empty() {
        return Ok(false);
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(false);
    };
    if !cache_equal(&saved, &shared) || saved.revision <= 0 {
        return Ok(false);
    }
    let Some(raw) = saved.document.as_ref() else {
        return Ok(false);
    };
    let Some(stage) = core::observe_exact_image(raw, &row.account_id, identity.day).map_err(db)?
    else {
        return Ok(false);
    };
    if stage == core::Stage::Initial {
        return Ok(false);
    }
    let body = core::expected_panel(identity.day, stage).map_err(db)?;
    let Some(fresh) =
        checked_optional_snapshot(session, services, &row, &identity.binding).map_err(db)?
    else {
        return Ok(false);
    };
    if !same_physical(&snapshot, &fresh)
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
    // The original dedicated Pixel visibility remains active through ready;
    // no generic shown/first_dispatch/fresh-return authority is minted.
    pixel.active_selection = Some(identity.clone());
    pixel.active_seen = true;
    if stage == core::Stage::Placed {
        extra.receipt = Some(Receipt {
            identity,
            profile: captured.clone(),
            physical: snapshot,
            document: saved,
            stage,
            origin: Origin::FreshPending,
        });
    }
    // Removed fresh view is read-only. No duplicate action authority from archive.
    Ok(true)
}

// Actual C1715 ready hook only. Fresh displayed stage2 alone is not enough.
pub(super) fn mark_ready(
    session: &Session,
    services: &Services,
    pixel: &State,
    extra: &mut DecorationState,
) -> io::Result<()> {
    let Some(prior) = extra.receipt.take() else {
        return Ok(());
    };
    if prior.origin != Origin::FreshPending {
        extra.receipt = Some(prior);
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    if pixel.market.is_some()
        || pixel.visitor_due_unverified
        || pixel.active_selection.as_ref() != Some(&prior.identity)
        || !current(
            session,
            services,
            &prior.profile,
            row,
            &prior.identity,
            false,
        )?
    {
        return Ok(());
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
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Some(physical) =
        checked_optional_snapshot(session, services, row, &prior.identity.binding).map_err(db)?
    else {
        return Ok(());
    };
    if saved != prior.document
        || !cache_equal(&saved, &shared)
        || !same_physical(&physical, &prior.physical)
        || !current(
            session,
            services,
            &prior.profile,
            row,
            &prior.identity,
            false,
        )?
    {
        return Ok(());
    }
    extra.receipt = Some(Receipt {
        origin: Origin::FreshReady,
        ..prior
    });
    Ok(())
}

// Opaque private verified current-owner bridge proof. No test or caller can
// construct one using a source receipt, raw archive, claimed balance or bool.
pub(crate) struct VerifiedDecoration {
    snapshot: NativeAccountSnapshot,
    document: JourneyDocument,
    owner: String,
    role: u16,
    day: i32,
    stage: core::Stage,
    origin: Origin,
}
impl VerifiedDecoration {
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
    pub(crate) fn stage(&self) -> core::Stage {
        self.stage
    }
    pub(crate) fn permits(&self, outcome: core::Expected) -> bool {
        matches!(
            (self.origin, self.stage, outcome),
            (
                Origin::Live { .. },
                core::Stage::Initial,
                core::Expected::Next(core::Stage::Placed)
            ) | (
                Origin::Live { .. },
                core::Stage::Placed,
                core::Expected::Next(core::Stage::Removed)
            ) | (
                Origin::Live { .. },
                core::Stage::Placed | core::Stage::Removed,
                core::Expected::Refused
            ) | (
                Origin::FreshReady,
                core::Stage::Placed,
                core::Expected::Next(core::Stage::Removed)
            ) | (
                Origin::FreshReady,
                core::Stage::Removed,
                core::Expected::Refused
            )
        )
    }
}

fn origin_current(services: &Services, pixel: &State, prior: &Receipt) -> io::Result<bool> {
    if pixel.visitor_due_unverified {
        return Ok(false);
    }
    match prior.origin {
        Origin::Live { due } => Ok(now_seconds(services)? < due
            && pixel
                .market
                .as_ref()
                .is_some_and(|(id, cutoff)| id == &prior.identity && *cutoff == due)),
        Origin::FreshReady => Ok(pixel.market.is_none()),
        Origin::FreshPending => Ok(false),
    }
}
fn verify(
    session: &Session,
    services: &Services,
    pixel: &State,
    prior: &Receipt,
    shared: &Option<JourneyDocument>,
) -> io::Result<Option<VerifiedDecoration>> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    if !origin_current(services, pixel, prior)?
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
    let Some(snapshot) =
        checked_snapshot(session, services, row, &prior.identity.binding).map_err(db)?
    else {
        return Ok(None);
    };
    if saved != prior.document
        || !cache_equal(&saved, shared)
        || !same_physical(&snapshot, &prior.physical)
        || !current(
            session,
            services,
            &prior.profile,
            row,
            &prior.identity,
            false,
        )?
        || !origin_current(services, pixel, prior)?
    {
        return Ok(None);
    }
    Ok(Some(VerifiedDecoration {
        snapshot,
        document: saved,
        owner: row.account_id.clone(),
        role: row.id,
        day: prior.identity.day,
        stage: prior.stage,
        origin: prior.origin,
    }))
}
fn send_packets(writer: &mut SharedWriter, packets: &[EntryPacket]) -> io::Result<()> {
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

// Future early exact C681 route under existing command guard only. Caller
// retires sibling dispatch permission after committed placement; keep
// existing market obligation (never fake timer/visitor state). Unknown
// request/unsupported origin is not modeled or newly authorized.
pub(super) fn try_action(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    pixel: &mut State,
    extra: &mut DecorationState,
    request: &[u8],
) -> io::Result<bool> {
    let Some(prior) = extra.receipt.take() else {
        return Ok(false);
    };
    if core::expected_step(prior.stage, request).is_none() {
        extra.receipt = Some(prior);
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
    if !pending.is_empty() {
        return Ok(true);
    }
    let Some(proof) = verify(session, services, pixel, &prior, &shared)? else {
        return Ok(true);
    };
    let Some(plan) = core::plan_current(&proof, request).map_err(db)? else {
        extra.receipt = Some(prior);
        return Ok(false);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(true);
    };
    if !current(
        session,
        services,
        &prior.profile,
        row,
        &prior.identity,
        false,
    )? || !origin_current(services, pixel, &prior)?
    {
        return Ok(true);
    }
    match plan {
        core::Plan::Refused(packet) => {
            send_packets(writer, &[packet])?;
            extra.receipt = Some(prior);
        }
        core::Plan::Save {
            write,
            next,
            packets,
        } => {
            let saved = match services.store.commit_pixel_entry_current(*write) {
                Ok(v) => v,
                Err(StoreError::CommitOutcomeUnknown) => {
                    return Err(db(StoreError::CommitOutcomeUnknown));
                }
                Err(_) => {
                    // No invented original SQL-fault response: if a definite
                    // unchanged current physical/state reread is provable, keep
                    // the valid prior for a genuine subsequent user action.
                    if verify(session, services, pixel, &prior, &shared)?.is_some() {
                        extra.receipt = Some(prior);
                    }
                    return Ok(true);
                }
            };
            *shared = Some(saved.clone());
            if next == core::Stage::Placed {
                pixel.first_dispatch = None;
            }
            // Keep existing market/timer obligation; no visitor authority is minted.
            if prior.document.revision.checked_add(1) != Some(saved.revision)
                || saved
                    .document
                    .as_ref()
                    .map(|raw| core::observe_exact_image(raw, &proof.owner, proof.day))
                    .transpose()
                    .map_err(db)?
                    .flatten()
                    != Some(next)
            {
                // Known committed cache is retained, but never publish a success
                // or retry under a mismatched source-shaped result.
                return Ok(true);
            }
            drop(pending);
            drop(shared);
            let Some(physical) =
                checked_snapshot(session, services, row, &prior.identity.binding).map_err(db)?
            else {
                return Ok(true);
            };
            if !same_physical(&physical, &prior.physical)
                || services.store.load_journey_document().ok().as_ref() != Some(&saved)
                || !current(
                    session,
                    services,
                    &prior.profile,
                    row,
                    &prior.identity,
                    false,
                )?
            {
                return Ok(true);
            }
            // No postcommit timeout denial. If packet delivery fails, the
            // durable source-shaped placed archive may be safely recovered
            // by the separately proven actual fresh current owner path.
            send_packets(writer, &packets)?;
            extra.receipt = Some(Receipt {
                document: saved,
                stage: next,
                ..prior
            });
        }
    }
    Ok(true)
}
