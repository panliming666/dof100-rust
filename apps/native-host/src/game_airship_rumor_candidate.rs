//! Exact first current-own paid rumor, fixed original source #669.
use super::*;
use crate::airship_first_fleet::rumor;
use crate::store::KnownRumor;

pub(in crate::game::airship_first_fleet_delivery) struct RumorPublished(Publication);
pub(in crate::game::airship_first_fleet_delivery) struct RumorReady(Publication);
impl RumorPublished {
    pub(in crate::game::airship_first_fleet_delivery) fn matches_observed(
        &self,
        profile: Option<&Profile>,
    ) -> bool {
        profile == Some(&self.0.profile)
    }
}
impl RumorReady {
    pub(in crate::game::airship_first_fleet_delivery) fn matches_observed(
        &self,
        profile: Option<&Profile>,
    ) -> bool {
        profile == Some(&self.0.profile)
    }
}
/// Called solely immediately after actual genuine A103 successful N2072 and existing capture_actual_publication.
pub(in crate::game::airship_first_fleet_delivery) fn capture_rumor(
    published: &FormationPublished,
) -> RumorPublished {
    RumorPublished(Publication {
        identity: published.0.identity.clone(),
        profile: published.0.profile.clone(),
        prior: published.0.prior.clone(),
    })
}
/// Caller must have completed actual class1 zero16 C1715 with source ACK.
pub(in crate::game::airship_first_fleet_delivery) fn observe_rumor_ready(
    session: &Session,
    services: &Services,
    state: &State,
    published: RumorPublished,
) -> Option<RumorReady> {
    let ready = observe_actual_ready(session, services, state, FormationPublished(published.0))?;
    Some(RumorReady(ready.0))
}
pub(in crate::game::airship_first_fleet_delivery) fn exact_request(body: &[u8]) -> bool {
    body == [0xfd, 9, 0, 0, 8, 0, 0, 0]
}
fn read_exact(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    document: &JourneyDocument,
) -> Option<FormationEvidence> {
    services
        .store
        .navigation_evidence(
            session.owner_snapshot.as_ref()?,
            &identity.binding.account,
            identity.binding.character,
            document,
        )
        .ok()
}
pub(crate) struct RumorWrite<'a> {
    published: Publication,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    row: &'a CharacterRecord,
    now: i64,
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}
impl RumorWrite<'_> {
    pub(crate) fn prior(&self) -> &FormationEvidence {
        &self.published.prior
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        self.row
    }
    pub(crate) fn seconds(&self) -> i64 {
        self.now
    }
    pub(crate) fn still_current(&self) -> bool {
        self.pending.is_empty()
            && self.shared.as_ref() == Some(self.prior().document())
            && current_active(
                self.session,
                self.services,
                self.state,
                &self.published.identity,
                &self.published.profile,
                false,
            )
    }
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownRumor) {
        *self.shared = Some(known.current().document().clone());
    }
}
pub(in crate::game::airship_first_fleet_delivery) struct RumorContext {
    identity: OwnerDay,
    profile: Profile,
    prior: FormationEvidence,
}
pub(in crate::game::airship_first_fleet_delivery) fn seal_rumor<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    ready: RumorReady,
    body: &[u8],
) -> Option<(RumorWrite<'a>, RumorContext)> {
    let published = ready.0;
    if !exact_request(body)
        || !current_active(
            session,
            services,
            state,
            &published.identity,
            &published.profile,
            false,
        )
    {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty()
        || shared.as_ref() != Some(published.prior.document())
        || evidence(session, services, &published.identity).as_ref() != Some(&published.prior)
    {
        return None;
    }
    let row = session.selected.as_ref()?;
    let now = trusted_seconds(services).ok()?;
    if day(now) != Some(published.identity.day)
        || rumor::first_paid_image(row, published.prior.document(), now, 24)
            .ok()?
            .is_none()
        || evidence(session, services, &published.identity).as_ref() != Some(&published.prior)
        || !current_active(
            session,
            services,
            state,
            &published.identity,
            &published.profile,
            false,
        )
    {
        return None;
    }
    let context = RumorContext {
        identity: published.identity.clone(),
        profile: published.profile.clone(),
        prior: published.prior.clone(),
    };
    Some((
        RumorWrite {
            published,
            session,
            services,
            state,
            row,
            now,
            shared,
            pending,
        },
        context,
    ))
}
pub(in crate::game::airship_first_fleet_delivery) fn publish_known_rumor(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    context: &RumorContext,
    known: &KnownRumor,
) -> io::Result<()> {
    if !current_active(
        session,
        services,
        state,
        &context.identity,
        &context.profile,
        false,
    ) {
        return Ok(());
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("rumor cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("rumor headers"))?;
    let current = known.current();
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let now = trusted_seconds(services)?;
    let Some(panel) = rumor::retained_paid_body(row, current.document(), now)
        .ok()
        .flatten()
    else {
        return Ok(());
    };
    let mut ack = vec![0u8; 45];
    ack[0] = 1;
    ack[1..9].copy_from_slice(&[0xfd, 9, 0, 0, 8, 0, 0, 0]);
    let section = [&panel[..0x44], &panel[0x4d0..0x890]].concat();
    if !pending.is_empty()
        || shared.as_ref() != Some(current.document())
        || !context.prior.same_physical(current)
        || context.prior.document().revision.checked_add(1) != Some(current.document().revision)
        || known.panel() != panel
        || !matches!(known.packets(), [first,second] if first.class==0 && first.opcode==2074 && !first.compressed && first.body==section && second.class==1 && second.opcode==681 && !second.compressed && second.body==ack)
        || read_exact(session, services, &context.identity, current.document()).as_ref()
            != Some(current)
        || read_exact(session, services, &context.identity, current.document()).as_ref()
            != Some(current)
        || !current_active(
            session,
            services,
            state,
            &context.identity,
            &context.profile,
            false,
        )
    {
        return Ok(());
    }
    for packet in known.packets() {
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

pub(in crate::game::airship_first_fleet_delivery) fn publish_paid_readonly(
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
    let Some(body) = rumor::retained_paid_body(row, document, now).ok().flatten() else {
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
    // No rumor/navigation marker, write, pending sale or next-stage grant.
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
