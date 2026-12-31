//! Exact current own first departure, already-visited same-region move and dock.
//! A new stage can only follow successfully sent source response bytes from the
//! actual prior known commit. Archived data can only render exact docked view.
use super::*;
use crate::airship_first_fleet::battle::ship_build;
use crate::airship_first_fleet::navigation as expected;
use crate::store::KnownNavigation;
use serde_json::Value;

#[path = "game_airship_manual_transit.rs"]
pub(in crate::game::airship_first_fleet_delivery) mod manual_transit;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Formed,
    Departed,
    Moved,
    GateMoved,
    Crossed,
    NewPortMoved,
    NewDocked,
    AutoStarted,
    EnemyMoved,
    Won,
    ShipBuild(usize),
}

fn exact(body: &[u8], values: &[i32]) -> bool {
    body.len() == values.len() * 4
        && body
            .chunks_exact(4)
            .zip(values)
            .all(|(bytes, value)| bytes == value.to_le_bytes())
}

// Only the exact source-verified fixed ordinary route; the current published
// owner-stage marker remains mandatory for every transition.
fn ship_build_index(stage: Stage) -> Option<usize> {
    match stage {
        Stage::Won => Some(0),
        Stage::ShipBuild(index) => Some(index),
        _ => None,
    }
}
fn transition(stage: Stage, body: &[u8]) -> Option<(Option<Stage>, u16)> {
    if let Some(index) = ship_build_index(stage) {
        let opcode = ship_build::step_opcode(index, body)?;
        return Some((
            ship_build::more(index).then_some(Stage::ShipBuild(index + 1)),
            opcode,
        ));
    }
    use Stage::*;
    match stage {
        Formed if exact(body, &[2557, 13]) => Some((Some(Departed), 2072)),
        Departed if exact(body, &[2557, 21, 12, 7]) => Some((Some(Moved), 2075)),
        Moved if exact(body, &[2557, 16, 301, 12, 7]) => Some((None, 2072)),
        Departed if exact(body, &[2557, 21, 11, 14]) => Some((Some(EnemyMoved), 2075)),
        EnemyMoved if exact(body, &[2557, 9, 108, 11, 14]) => Some((Some(Won), 2076)),
        Departed if exact(body, &[2557, 21, 17, 0]) => Some((Some(GateMoved), 2075)),
        GateMoved if exact(body, &[2557, 14, 4, 2, 17, 23]) => Some((Some(Crossed), 2074)),
        Crossed if exact(body, &[2557, 21, 23, 22]) => Some((Some(NewPortMoved), 2075)),
        NewPortMoved if exact(body, &[2557, 16, 302, 23, 22]) => Some((Some(NewDocked), 2072)),
        NewDocked if exact(body, &[2557, 12, 301]) => Some((Some(AutoStarted), 2072)),
        _ => None,
    }
}
pub(in crate::game::airship_first_fleet_delivery) fn exact_request(body: &[u8]) -> bool {
    [
        Stage::Formed,
        Stage::Departed,
        Stage::Moved,
        Stage::GateMoved,
        Stage::Crossed,
        Stage::NewPortMoved,
        Stage::NewDocked,
        Stage::EnemyMoved,
    ]
    .into_iter()
    .any(|stage| transition(stage, body).is_some())
        || ship_build::route_request(body)
}

// Independent nonserializable observation of actual source formation wire
// publication. The future caller may invoke the constructor only after
// the genuine known-commit N2073 and ACK both successfully reach the same
// current endpoint via its actual command path. No fresh C4 or archived
// formed-only view can mint this observed current-session prior.
pub(in crate::game::airship_first_fleet_delivery) struct NavigationPublished {
    identity: OwnerDay,
    profile: Profile,
    evidence: FormationEvidence,
    stage: Stage,
    auto_started: Option<(i64, std::time::Instant)>,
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

pub(in crate::game::airship_first_fleet_delivery) fn observe_actual_formation_publication(
    session: &Session,
    services: &Services,
    state: &State,
    context: &FormationContext,
    known: &KnownFormation,
    actually_sent_dock: &[u8],
    actually_sent_ack: &[u8],
) -> Option<NavigationPublished> {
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
    Some(NavigationPublished {
        identity: context.identity.clone(),
        profile: context.profile.clone(),
        evidence: first,
        stage: Stage::Formed,
        auto_started: None,
    })
}

impl NavigationPublished {
    pub(in crate::game::airship_first_fleet_delivery) fn matches_observed_profile(
        &self,
        observed: Option<&Profile>,
    ) -> bool {
        observed == Some(&self.profile)
    }
    pub(in crate::game::airship_first_fleet_delivery) fn accepts(&self, body: &[u8]) -> bool {
        transition(self.stage, body).is_some()
            || (self.stage == Stage::Won && exact(body, &[2557, 9, 108, 11, 14]))
    }
    pub(in crate::game::airship_first_fleet_delivery) fn due(&self, services: &Services) -> bool {
        self.stage == Stage::AutoStarted
            && self.auto_started.as_ref().is_some_and(|(due, clock)| {
                trusted_seconds(services)
                    .ok()
                    .is_some_and(|now| now >= *due)
                    && clock.elapsed() >= std::time::Duration::from_secs(30)
            })
    }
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

// The actual command owns both existing cache guards and the private prior
// publication marker by value. Neither archive nor packet constructs this.
pub(crate) struct NavigationWrite<'a> {
    published: NavigationPublished,
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    now: i64,
    row: &'a CharacterRecord,
    request: Vec<u8>,
    arriving: bool,
    shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
}
impl NavigationWrite<'_> {
    pub(crate) fn prior(&self) -> &FormationEvidence {
        &self.published.evidence
    }
    pub(crate) fn request(&self) -> &[u8] {
        &self.request
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        self.row
    }
    pub(crate) fn seconds(&self) -> i64 {
        self.now
    }
    pub(crate) fn ship_build_index(&self) -> Option<usize> {
        ship_build_index(self.published.stage)
    }
    pub(crate) fn fighting(&self) -> bool {
        (self.published.stage == Stage::EnemyMoved && exact(&self.request, &[2557, 9, 108, 11, 14]))
            || self
                .ship_build_index()
                .is_some_and(|i| ship_build::step_opcode(i, &self.request) == Some(2076))
    }
    pub(crate) fn arriving(&self) -> bool {
        self.arriving
    }
    pub(crate) fn still_current(&self) -> bool {
        self.pending.is_empty()
            && self.shared.as_ref() == Some(self.prior().document())
            && (!self.arriving || self.published.due(self.services))
            && current_active(
                self.session,
                self.services,
                self.state,
                &self.published.identity,
                &self.published.profile,
                false,
            )
    }
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownNavigation) {
        *self.shared = Some(known.current().document().clone());
    }
}

pub(in crate::game::airship_first_fleet_delivery) struct NavigationContext {
    identity: OwnerDay,
    profile: Profile,
    next: Option<Stage>,
    opcode: u16,
    arriving: bool,
}
impl NavigationPublished {
    pub(in crate::game::airship_first_fleet_delivery) fn context(
        &self,
        body: &[u8],
    ) -> Option<NavigationContext> {
        let (next, opcode) = transition(self.stage, body)?;
        Some(NavigationContext {
            identity: self.identity.clone(),
            profile: self.profile.clone(),
            next,
            opcode,
            arriving: false,
        })
    }
    pub(in crate::game::airship_first_fleet_delivery) fn due_context(
        &self,
    ) -> Option<NavigationContext> {
        (self.stage == Stage::AutoStarted).then(|| NavigationContext {
            identity: self.identity.clone(),
            profile: self.profile.clone(),
            next: None,
            opcode: 2072,
            arriving: true,
        })
    }
}

pub(in crate::game::airship_first_fleet_delivery) fn seal_navigation<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    published: NavigationPublished,
    body: &[u8],
) -> Option<NavigationWrite<'a>> {
    if !published.accepts(body)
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
    let opcode = transition(published.stage, body)?.1;
    let valid_plan = if let Some(index) = ship_build_index(published.stage) {
        let plan =
            ship_build::expected_ship_build(row, first.document(), now, index, body).ok()??;
        plan.next_document
            .as_ref()
            .is_some_and(|(r, _)| first.document().revision.checked_add(1) == Some(*r))
            && plan.sections.first().is_some_and(|(op, _)| *op == opcode)
            && (if opcode == 2076 {
                plan.sections.iter().map(|(op, _)| *op).eq([2076, 2074])
            } else {
                plan.sections.len() == 1
            })
    } else if published.stage == Stage::EnemyMoved {
        let plan = crate::airship_first_fleet::battle::expected_battle_write(
            row,
            first.document(),
            now,
            body,
        )
        .ok()??;
        plan.next_document
            .as_ref()
            .is_some_and(|(r, _)| first.document().revision.checked_add(1) == Some(*r))
            && plan.sections.iter().map(|(op, _)| *op).eq([2076, 2074])
            && opcode == 2076
    } else {
        let plan = expected::expected_navigation(row, first.document(), now, body).ok()??;
        plan.section_opcode == opcode
            && first.document().revision.checked_add(1) == Some(plan.next_document.0)
    };
    if !valid_plan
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
    Some(NavigationWrite {
        published,
        session,
        services,
        state,
        now,
        row,
        request: body.to_vec(),
        arriving: false,
        shared,
        pending,
    })
}

// The existing trusted heartbeat, not a client-provided time, is the only
// caller. The same current publication marker, locks and evidence are required.
pub(in crate::game::airship_first_fleet_delivery) fn seal_due_navigation<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    published: NavigationPublished,
) -> Option<NavigationWrite<'a>> {
    if !published.due(services)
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
    let plan = expected::expected_natural_arrival(row, first.document(), now).ok()??;
    if plan.section_opcode != 2072
        || !plan.ack_body.is_empty()
        || first.document().revision.checked_add(1) != Some(plan.next_document.0)
        || read_exact(session, services, &published.identity, first.document()).as_ref()
            != Some(&first)
        || !published.due(services)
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
    Some(NavigationWrite {
        published,
        session,
        services,
        state,
        now,
        row,
        request: Vec::new(),
        arriving: true,
        shared,
        pending,
    })
}

// The known commit has already updated the cache. Recheck exact current
// physical/document, and publish the source section before its ACK. Only
// actual successful sends permit the subsequent narrow stage.
pub(in crate::game::airship_first_fleet_delivery) fn publish_known_navigation(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    context: &NavigationContext,
    known: &KnownNavigation,
) -> io::Result<Option<NavigationPublished>> {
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
        .map_err(|_| io::Error::other("navigation cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("navigation headers"))?;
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
    {
        return Ok(None);
    }
    let (opcode, section, ack) = known.packets();
    if opcode != context.opcode
        || (if context.opcode == 2076 {
            !matches!(known.extra_sections(), [(2074, _)])
        } else {
            !known.extra_sections().is_empty()
        })
        || (if context.arriving {
            !ack.is_empty()
        } else {
            ack.len() != 45
        })
    {
        return Ok(None);
    }
    writer.write_packet(MessageKey { class: 0, opcode }, section, false)?;
    for (extra_opcode, body) in known.extra_sections() {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: *extra_opcode,
            },
            body,
            false,
        )?;
    }
    if !context.arriving {
        writer.write_packet(
            MessageKey {
                class: 1,
                opcode: 681,
            },
            ack,
            false,
        )?;
    }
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
    let Some(stage) = context.next else {
        return Ok(None);
    };
    let auto_started = if stage == Stage::AutoStarted {
        let Some(due) = current
            .document()
            .document
            .as_ref()
            .and_then(|v| v.get("Festivals"))
            .and_then(|v| v.get(&context.identity.binding.account))
            .and_then(|v| v.get("Air2557"))
            .and_then(|v| v.get("ArriveAt"))
            .and_then(Value::as_i64)
        else {
            return Ok(None);
        };
        Some((due, std::time::Instant::now()))
    } else {
        None
    };
    Ok(Some(NavigationPublished {
        identity: context.identity.clone(),
        profile: context.profile.clone(),
        evidence: current.clone(),
        stage,
        auto_started,
    }))
}

// Exact docked version5 read-only; a fresh C4/Added observation can display
// already retained state but cannot mint a current-session action marker.
pub(in crate::game::airship_first_fleet_delivery) fn publish_docked_readonly(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
    selection: bool,
) -> io::Result<bool> {
    if !formed_current(session, services, identity, profile, selection) {
        return Ok(false);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(false);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(false);
    };
    let Some(document) = shared.as_ref() else {
        return Ok(false);
    };
    if !pending.is_empty() {
        return Ok(false);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Ok(now) = trusted_seconds(services) else {
        return Ok(false);
    };
    if day(now) != Some(identity.day) {
        return Ok(false);
    }
    let Some(body) = expected::retained_docked_body(row, document, now)
        .ok()
        .flatten()
    else {
        return Ok(false);
    };
    let Some(first) = read_exact(session, services, identity, document) else {
        return Ok(false);
    };
    if read_exact(session, services, identity, document).as_ref() != Some(&first)
        || !formed_current(session, services, identity, profile, selection)
    {
        return Ok(false);
    }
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

// Exact normal same-day returned archive, read-only during actual selection.
pub(in crate::game::airship_first_fleet_delivery) fn publish_returned_readonly(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    identity: &OwnerDay,
    profile: &Profile,
) -> io::Result<bool> {
    let selection = true;
    if !formed_current(session, services, identity, profile, selection) {
        return Ok(false);
    }
    let Ok(shared) = services.auction.lock() else {
        return Ok(false);
    };
    let Ok(pending) = services.pending_mail_headers.lock() else {
        return Ok(false);
    };
    let Some(document) = shared.as_ref() else {
        return Ok(false);
    };
    if !pending.is_empty() {
        return Ok(false);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Ok(now) = trusted_seconds(services) else {
        return Ok(false);
    };
    if day(now) != Some(identity.day) {
        return Ok(false);
    }
    let Some(body) = expected::retained_auto_returned_body(row, document, now)
        .ok()
        .flatten()
    else {
        return Ok(false);
    };
    let Some(first) = read_exact(session, services, identity, document) else {
        return Ok(false);
    };
    if read_exact(session, services, identity, document).as_ref() != Some(&first)
        || !formed_current(session, services, identity, profile, selection)
    {
        return Ok(false);
    }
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

// The already collected reply is a read-only replay from the actual known live Won marker.
pub(in crate::game::airship_first_fleet_delivery) fn replay_won_battle(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    published: &NavigationPublished,
    request: &[u8],
) -> io::Result<bool> {
    if published.stage != Stage::Won || !exact(request, &[2557, 9, 108, 11, 14]) {
        return Ok(false);
    }
    if !current_active(
        session,
        services,
        state,
        &published.identity,
        &published.profile,
        false,
    ) {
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
    let Some(plan) = crate::airship_first_fleet::battle::expected_battle_replay(
        row,
        published.evidence.document(),
        now,
        request,
    )
    .ok()
    .flatten() else {
        return Ok(false);
    };
    if read_exact(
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
    for (opcode, body) in &plan.sections {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: *opcode,
            },
            body,
            false,
        )?;
    }
    writer.write_packet(
        MessageKey {
            class: 1,
            opcode: 681,
        },
        &plan.ack_body,
        false,
    )?;
    Ok(true)
}

pub(in crate::game::airship_first_fleet_delivery) fn publish_battle_won_readonly(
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
    let Some(body) = crate::airship_first_fleet::battle::retained_won_body(row, document, now)
        .ok()
        .flatten()
        .or_else(|| {
            ship_build::retained_ship_build_body(row, document, now)
                .ok()
                .flatten()
        })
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
