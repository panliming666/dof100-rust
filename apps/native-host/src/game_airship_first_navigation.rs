//! Exact current own first departure, already-visited same-region move and dock.
//! A new stage can only follow successfully sent source response bytes from the
//! actual prior known commit. Archived data can only render exact docked view.
use super::*;
use crate::airship_first_fleet::navigation as expected;
use crate::store::KnownNavigation;

#[path = "game_airship_manual_transit.rs"]
pub(in crate::game::airship_first_fleet_delivery) mod manual_transit;

#[derive(Clone, Copy)]
enum Stage {
    Formed,
    Departed,
    Moved,
}

fn exact(body: &[u8], values: &[i32]) -> bool {
    body.len() == values.len() * 4
        && body
            .chunks_exact(4)
            .zip(values)
            .all(|(bytes, value)| bytes == value.to_le_bytes())
}
pub(in crate::game::airship_first_fleet_delivery) fn exact_request(body: &[u8]) -> bool {
    exact(body, &[2557, 13])
        || exact(body, &[2557, 21, 12, 7])
        || exact(body, &[2557, 16, 301, 12, 7])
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
        match self.stage {
            Stage::Formed => exact(body, &[2557, 13]),
            Stage::Departed => exact(body, &[2557, 21, 12, 7]),
            Stage::Moved => exact(body, &[2557, 16, 301, 12, 7]),
        }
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
    pub(crate) fn adopt_known_cache(&mut self, known: &KnownNavigation) {
        *self.shared = Some(known.current().document().clone());
    }
}

pub(in crate::game::airship_first_fleet_delivery) struct NavigationContext {
    identity: OwnerDay,
    profile: Profile,
    stage: Stage,
}

impl NavigationPublished {
    pub(in crate::game::airship_first_fleet_delivery) fn context(&self) -> NavigationContext {
        NavigationContext {
            identity: self.identity.clone(),
            profile: self.profile.clone(),
            stage: self.stage,
        }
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
    let plan = expected::expected_navigation(row, first.document(), now, body).ok()??;
    let opcode = match published.stage {
        Stage::Departed => 2075,
        _ => 2072,
    };
    if plan.section_opcode != opcode
        || first.document().revision.checked_add(1) != Some(plan.next_document.0)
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
    let expected_opcode = match context.stage {
        Stage::Departed => 2075,
        _ => 2072,
    };
    if opcode != expected_opcode {
        return Ok(None);
    }
    writer.write_packet(MessageKey { class: 0, opcode }, section, false)?;
    writer.write_packet(
        MessageKey {
            class: 1,
            opcode: 681,
        },
        ack,
        false,
    )?;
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
    let stage = match context.stage {
        Stage::Formed => Stage::Departed,
        Stage::Departed => Stage::Moved,
        Stage::Moved => return Ok(None),
    };
    Ok(Some(NavigationPublished {
        identity: context.identity.clone(),
        profile: context.profile.clone(),
        evidence: current.clone(),
        stage,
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
