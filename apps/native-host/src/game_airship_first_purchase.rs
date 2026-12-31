//! Exact first current-own source purchase and genuinely fresh first sale.
//! No generic trade, queue tracker, other item/port, route or reward.
use super::*;
use crate::airship_first_fleet::trade as expected;
use crate::store::KnownTrade;
use crate::town_entry::EntryPacket;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TradeStage {
    Buy,
    Sale,
    Sold,
}
const REQUEST: [i32; 3] = [2557, 7, 1];
const SALE_REQUEST: [i32; 3] = [2557, 5, 0];

fn exact_request(body: &[u8], values: [i32; 3]) -> bool {
    body.len() == 12
        && body
            .chunks_exact(4)
            .zip(values)
            .all(|(bytes, value)| bytes == value.to_le_bytes())
}

// Independent nonserializable observation of actual source formation wire
// publication. The future caller may invoke the constructor only after
// the genuine known-commit N2073 and ACK both successfully reach the same
// current endpoint via its actual command path. No fresh C4 or archived
// formed-only view can mint this observed current-session prior.
pub(in crate::game::airship_first_fleet_delivery) struct TradePublished {
    identity: OwnerDay,
    profile: Profile,
    evidence: FormationEvidence,
    stage: TradeStage,
    queued_bytes: i32,
    before_sale_refresh: bool,
}

fn formed_evidence(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
) -> Option<FormationEvidence> {
    let cached = session.owner_snapshot.as_ref()?;
    services
        .store
        .formed_formation_evidence(
            cached,
            &identity.binding.account,
            identity.binding.character,
            identity.day,
        )
        .ok()
}

pub(in crate::game::airship_first_fleet_delivery) fn observe_actual_formation_for_purchase(
    session: &Session,
    services: &Services,
    state: &State,
    context: &FormationContext,
    known: &KnownFormation,
    actually_sent_dock: &[u8],
    actually_sent_ack: &[u8],
) -> Option<TradePublished> {
    let (expected_dock, expected_ack) = known.packets();
    if actually_sent_dock != expected_dock
        || actually_sent_ack != expected_ack
        || !current_active(
            session,
            services,
            state,
            &context.identity,
            &context.profile,
            false,
        )
    {
        return None;
    }
    let shared = services.auction.lock().ok()?;
    let pending = services.pending_mail_headers.lock().ok()?;
    if !pending.is_empty() || shared.as_ref() != Some(known.saved()) {
        return None;
    }
    let first = formed_evidence(session, services, &context.identity)?;
    if !known.matches_formed(&first)
        || formed_evidence(session, services, &context.identity).as_ref() != Some(&first)
        || !current_active(
            session,
            services,
            state,
            &context.identity,
            &context.profile,
            false,
        )
    {
        return None;
    }
    Some(TradePublished {
        identity: context.identity.clone(),
        profile: context.profile.clone(),
        evidence: first,
        stage: TradeStage::Buy,
        queued_bytes: 0,
        before_sale_refresh: false,
    })
}

pub(in crate::game::airship_first_fleet_delivery) fn trade_request(body: &[u8]) -> bool {
    exact_request(body, REQUEST) || exact_request(body, SALE_REQUEST)
}
impl TradePublished {
    pub(in crate::game::airship_first_fleet_delivery) fn matches_observed_profile(
        &self,
        observed: Option<&Profile>,
    ) -> bool {
        observed == Some(&self.profile)
    }
    pub(in crate::game::airship_first_fleet_delivery) fn accepts(&self, body: &[u8]) -> bool {
        exact_request(
            body,
            if self.stage == TradeStage::Buy {
                REQUEST
            } else {
                SALE_REQUEST
            },
        )
    }
    pub(in crate::game::airship_first_fleet_delivery) fn observe_frame(
        &mut self,
        len: usize,
    ) -> io::Result<()> {
        let len = i32::try_from(len).map_err(|_| io::Error::other("airship frame length"))?;
        self.before_sale_refresh = self.sold() && self.queued_bytes > 0;
        self.queued_bytes = self.queued_bytes.saturating_sub(len).max(0);
        Ok(())
    }
    pub(in crate::game::airship_first_fleet_delivery) fn sold(&self) -> bool {
        self.stage == TradeStage::Sold
    }
    pub(in crate::game::airship_first_fleet_delivery) fn context(&self) -> TradeContext {
        TradeContext {
            identity: self.identity.clone(),
            profile: self.profile.clone(),
            stage: self.stage,
        }
    }
}

fn read_exact(
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    document: &JourneyDocument,
) -> Option<FormationEvidence> {
    // Existing typed exact owner scalar fingerprint reader only; no
    // navigation or trade admission is implied by this read.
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

fn expected_positive_order(stage: TradeStage, packets: &[EntryPacket]) -> bool {
    let order: &[(u8, u16)] = match stage {
        TradeStage::Buy => &[(0, 2075), (1, 681), (0, 488), (0, 488)],
        TradeStage::Sale => &[(0, 2075), (0, 2074), (1, 681), (0, 488), (0, 488)],
        TradeStage::Sold => return false,
    };
    packets.len() == order.len()
        && packets
            .iter()
            .zip(order)
            .all(|(p, (class, opcode))| p.class == *class && p.opcode == *opcode && !p.compressed)
}

pub(crate) struct TradeWrite<'a> {
    published: TradePublished,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    row: &'a CharacterRecord,
    now: i64,
    request: [u8; 12],
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}
impl TradeWrite<'_> {
    pub(crate) fn prior(&self) -> &FormationEvidence {
        &self.published.evidence
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        self.row
    }
    pub(crate) fn seconds(&self) -> i64 {
        self.now
    }
    pub(crate) fn request(&self) -> &[u8] {
        &self.request
    }
    pub(crate) fn matches_plan(&self, packets: &[EntryPacket]) -> bool {
        expected_positive_order(self.published.stage, packets)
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
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownTrade) {
        *self.shared = Some(known.current().document().clone());
    }
}

pub(in crate::game::airship_first_fleet_delivery) struct TradeContext {
    identity: OwnerDay,
    profile: Profile,
    stage: TradeStage,
}

pub(in crate::game::airship_first_fleet_delivery) fn seal_trade<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    published: TradePublished,
    body: &[u8],
) -> Option<TradeWrite<'a>> {
    let request: [u8; 12] = body.try_into().ok()?;
    if published.sold()
        || !published.accepts(body)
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
    if !pending.is_empty() || shared.as_ref() != Some(published.evidence.document()) {
        return None;
    }
    let first = read_exact(
        session,
        services,
        &published.identity,
        published.evidence.document(),
    )?;
    if first != published.evidence {
        return None;
    }
    let row = session.selected.as_ref()?;
    let now = trusted_seconds(services).ok()?;
    if day(now) != Some(published.identity.day) {
        return None;
    }
    let plan = expected::expected_trade(row, first.document(), now, body).ok()??;
    if first.document().revision.checked_add(1) != Some(plan.next_document.as_ref()?.0)
        || plan.additional_source_feedback_count != 0
        || !expected_positive_order(published.stage, &plan.exact_packets)
        || read_exact(session, services, &published.identity, first.document()).as_ref()
            != Some(&first)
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
    Some(TradeWrite {
        published,
        session,
        services,
        state,
        row,
        now,
        request,
        shared,
        pending,
    })
}

fn send_packets(writer: &mut SharedWriter, packets: &[EntryPacket]) -> io::Result<()> {
    for p in packets {
        writer.write_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            &p.body,
            p.compressed,
        )?;
    }
    Ok(())
}

/// Publish known exact positive source response only. A buy never mints
/// a same-connection sale token; sale fresh readiness is independent.
/// Sold publication permits only the narrow sequential empty refusal.
pub(in crate::game::airship_first_fleet_delivery) fn publish_known_trade(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    context: &TradeContext,
    known: &KnownTrade,
    unread: impl FnOnce() -> io::Result<i32>,
) -> io::Result<Option<TradePublished>> {
    if !current_active(
        session,
        services,
        state,
        &context.identity,
        &context.profile,
        false,
    ) {
        return Ok(None);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("trade cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("trade headers"))?;
    let current = known.current();
    if !pending.is_empty()
        || shared.as_ref() != Some(current.document())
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
        || !expected_positive_order(context.stage, known.packets())
    {
        return Ok(None);
    }
    let queued_bytes = if context.stage == TradeStage::Sale {
        unread().ok().filter(|n| *n >= 0).unwrap_or(0)
    } else {
        0
    };
    send_packets(writer, known.packets())?;
    if context.stage != TradeStage::Sale
        || !current_active(
            session,
            services,
            state,
            &context.identity,
            &context.profile,
            false,
        )
    {
        return Ok(None);
    }
    Ok(Some(TradePublished {
        identity: context.identity.clone(),
        profile: context.profile.clone(),
        evidence: current.clone(),
        stage: TradeStage::Sold,
        queued_bytes,
        before_sale_refresh: false,
    }))
}

pub(in crate::game::airship_first_fleet_delivery) enum RetainedPublication {
    BoughtFresh(Box<TradePublished>),
    ReadOnly,
}

/// Current exact bought/sold read-only source N2072. Only the actual first
/// C4 on a separately authenticated fresh connection can supply fresh=true.
/// Bought publication is not ready until actual C1715. Sold never grants.
pub(in crate::game::airship_first_fleet_delivery) fn publish_retained_trade(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
    selection: bool,
    fresh: bool,
) -> io::Result<Option<RetainedPublication>> {
    if !formed_current(session, services, identity, profile, selection) {
        return Ok(None);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(None);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(None);
    };
    let Some(document) = shared.as_ref() else {
        return Ok(None);
    };
    if !pending.is_empty() {
        return Ok(None);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    let Ok(now) = trusted_seconds(services) else {
        return Ok(None);
    };
    if day(now) != Some(identity.day) {
        return Ok(None);
    }
    let Some((kind, body)) = expected::retained_trade_body(row, document, now)
        .ok()
        .flatten()
    else {
        return Ok(None);
    };
    let Some(first) = read_exact(session, services, identity, document) else {
        return Ok(None);
    };
    if read_exact(session, services, identity, document).as_ref() != Some(&first)
        || !formed_current(session, services, identity, profile, selection)
    {
        return Ok(None);
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2072,
        },
        &body,
        false,
    )?;
    if selection
        && fresh
        && kind == expected::RetainedTradeKind::Bought
        && formed_current(session, services, identity, profile, selection)
    {
        Ok(Some(RetainedPublication::BoughtFresh(Box::new(
            TradePublished {
                identity: identity.clone(),
                profile: profile.clone(),
                evidence: first,
                stage: TradeStage::Sale,
                queued_bytes: 0,
                before_sale_refresh: false,
            },
        ))))
    } else {
        Ok(Some(RetainedPublication::ReadOnly))
    }
}

pub(in crate::game::airship_first_fleet_delivery) fn confirm_actual_sale_ready(
    session: &Session,
    services: &Services,
    state: &State,
    published: TradePublished,
) -> Option<TradePublished> {
    if published.stage != TradeStage::Sale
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
        || shared.as_ref() != Some(published.evidence.document())
        || read_exact(
            session,
            services,
            &published.identity,
            published.evidence.document(),
        )
        .as_ref()
            != Some(&published.evidence)
        || read_exact(
            session,
            services,
            &published.identity,
            published.evidence.document(),
        )
        .as_ref()
            != Some(&published.evidence)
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
    Some(published)
}

/// One no-write sequential empty-slot refusal only, after the current
/// source sold panel and exact response. The source static default receipt
/// text is used; the previous actual oracle asserted count/order only.
/// Only actual prior sold publication and its queued local ordinary frame boundary; no new positive authorization.
pub(in crate::game::airship_first_fleet_delivery) fn publish_empty_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    published: TradePublished,
    body: &[u8],
) -> io::Result<bool> {
    if !published.sold()
        || !published.accepts(body)
        || !current_active(
            session,
            services,
            state,
            &published.identity,
            &published.profile,
            false,
        )
    {
        return Ok(false);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(false);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(false);
    };
    if !pending.is_empty() || shared.as_ref() != Some(published.evidence.document()) {
        return Ok(false);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Ok(now) = trusted_seconds(services) else {
        return Ok(false);
    };
    if day(now) != Some(published.identity.day) {
        return Ok(false);
    }
    let Some(mut plan) = expected::expected_trade(row, published.evidence.document(), now, body)
        .ok()
        .flatten()
    else {
        return Ok(false);
    };
    if plan.next_document.is_some()
        || plan.additional_source_feedback_count != 2
        || plan
            .exact_packets
            .iter()
            .map(|p| (p.class, p.opcode))
            .collect::<Vec<_>>()
            != [(0, 2072), (1, 681)]
        || read_exact(
            session,
            services,
            &published.identity,
            published.evidence.document(),
        )
        .as_ref()
            != Some(&published.evidence)
        || read_exact(
            session,
            services,
            &published.identity,
            published.evidence.document(),
        )
        .as_ref()
            != Some(&published.evidence)
        || !current_active(
            session,
            services,
            state,
            &published.identity,
            &published.profile,
            false,
        )
    {
        return Ok(false);
    }
    crate::ordinary3_entry::feedback(
        &mut plan.exact_packets,
        if published.before_sale_refresh {
            "飞空艇 · 上一笔交易后该格的货物有变化，请看刷新后的货舱再选。本次未扣货物或银币。"
        } else {
            "飞空艇 · 交易未完成。请核对货舱和当前港口后重试。本次未扣货物或银币。"
        },
    )
    .map_err(db)?;
    send_packets(writer, &plan.exact_packets)?;
    Ok(true)
}
