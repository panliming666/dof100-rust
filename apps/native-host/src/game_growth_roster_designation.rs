//! A032 detached current-owner CharacterList witness only. Original #661
//! actual verified one first source roster designation, repeated read and
//! closed/invalid rejection. No registration, SQL writer, packet output,
//! C4/Town, choice/progress/reward/delete or generic activity authority.
//! Future caller must invoke only after actual successful C1 and explicit
//! successful C8 roster publication, and retire on real lifecycle change.
use super::{Services, Session, SharedWriter, send};
use crate::{
    growth_roster_designation::{
        Context, NewRegistration, Observation, Plan, exact_request, plan,
        prior_zero::{CurrentPrior, plan_current_prior_zero},
        reply,
    },
    journey::service_day,
    online_delivery::PeerEndpoint,
    store::{
        CharacterRecord, JourneyDocument, KnownRosterDesignation, PriorZeroRead, RosterRead,
        RosterWriteOutcome, StoreError,
    },
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read},
    sync::{Arc, MutexGuard},
};

const CONFIG_LIMIT: u64 = 1_048_576;

pub(super) fn capture_profile(services: &Services) -> Option<Observation> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected {
        return None;
    }
    let file = File::open(services.activity_file.as_ref()?).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut raw = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut raw).ok()?;
    if raw.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let observed = Observation::checked(&raw, &live)?;
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Some(observed)
}
fn now_day(services: &Services) -> Option<i32> {
    service_day(i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?)
        .ok()
        .filter(|day| *day > 0)
}

/// This narrowly proven original scope was one own authenticated roster
/// and no selected online actor. The current source endpoint identity is
/// checked against the real registry, not a packet assertion. No MAC or
/// credential content is read/copied.
fn current_account<'a>(session: &'a Session, services: &Services) -> Option<&'a str> {
    let account = session.account.as_deref().filter(|a| !a.is_empty())?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || session.channel_reconnect
        || session.rejected
        || session.selected.is_some()
        || session.entry_quest_pending
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.pending_room.is_some()
        || room.active_dungeon_route.is_some()
        || room.settlement_started
        || room.settlement_published
        || !matches!(
            room.phase.as_str(),
            "Connected" | "Roster" | "CharacterList"
        )
    {
        return None;
    }
    {
        // Same lock order as actual PeerOwnership::retire.
        let online = services.online.lock().ok()?;
        let endpoints = services.peer_endpoints.lock().ok()?;
        if !online.is_empty()
            || endpoints.len() != 1
            || !endpoints
                .get(&session.peer)
                .is_some_and(|current| Arc::ptr_eq(current, &session.endpoint))
        {
            return None;
        }
    }
    if session.endpoint.binding().ok()?.is_some() {
        return None;
    }
    Some(account)
}

/// Use only already authenticated own cached roster physical view/role.
/// No separate raw account/global lookup. The future dedicated SQL current
/// read must independently recheck exact indexed own singleton and row.
fn own_roster_row<'a>(session: &'a Session, account: &str) -> Option<&'a CharacterRecord> {
    let cached = session.owner_snapshot.as_ref()?;
    let [row] = session.roster.as_slice() else {
        return None;
    };
    let requested = session.roster_authority.get(&row.id)?;
    if cached.account.id != account
        || cached.revision <= 0
        || cached.characters.as_slice() != std::slice::from_ref(row)
        || session.roster_authority.len() != 1
        || requested.row != *row
        || requested.fixed_revision.is_some()
        || row.account_id != account
        || row.id == 0
        || row.slot != 0
        || !crate::growth_welcome_first::welcome_role(row)
        || row.job != 2
    {
        return None;
    }
    let state = row.state().ok()?;
    if state.get("grow_type").and_then(serde_json::Value::as_u64) != Some(1)
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
        || cached
            .globals
            .get("AccountFixedMaterialBlocks")
            .and_then(|v| v.get(account))
            .is_some()
    {
        return None;
    }
    Some(row)
}

struct Login {
    account: String,
    peer: u32,
    endpoint: Arc<PeerEndpoint>,
}
impl Login {
    fn matches(&self, session: &Session, services: &Services) -> bool {
        self.peer == session.peer
            && Arc::ptr_eq(&self.endpoint, &session.endpoint)
            && current_account(session, services) == Some(self.account.as_str())
    }
}

struct Roster {
    row: CharacterRecord,
    day: i32,
    prior_zero: Option<PriorZeroRead>,
}

pub(super) struct ReturnedWelcome {
    account: String,
    peer: u32,
    endpoint: Arc<PeerEndpoint>,
    read: crate::growth_welcome_first::admission::OwnRead,
    profile: Observation,
    day: i32,
}
impl ReturnedWelcome {
    fn roster_current(&self, s: &Session, v: &Services) -> bool {
        current_account(s, v) == Some(self.account.as_str())
            && s.peer == self.peer
            && Arc::ptr_eq(&s.endpoint, &self.endpoint)
            && own_roster_row(s, &self.account) == Some(&self.read.row)
            && now_day(v) == Some(self.day)
            && capture_profile(v).as_ref() == Some(&self.profile)
            && s.owner_snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.revision == self.read.world_revision
                    && snapshot
                        .globals
                        .get("BladeSong")
                        .and_then(|b| b.get(&self.account))
                        == Some(&self.read.own_registration)
            })
    }
}
pub(super) fn capture_retained_return(
    s: &Session,
    v: &Services,
    exact: bool,
) -> Option<ReturnedWelcome> {
    if !exact || s.verified_mac.is_none() || s.entry_quest_pending {
        return None;
    }
    let snapshot = s.owner_snapshot.as_ref()?;
    let selected = s.selected.as_ref()?;
    let room = &s.room_runtime;
    if room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.backpack_init_sent
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.active_dungeon_route.is_some()
        || room.dungeon_id != 0
    {
        return None;
    }
    let binding = super::sole_ordinary_hero_owner(s, v, Some(snapshot))?;
    if v.town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let day = now_day(v)?;
    let now = i64::try_from(v.clock.unix_millis().ok()? / 1000).ok()?;
    let profile = capture_profile(v)?;
    let read = v
        .store
        .growth_welcome_current_read(&binding.account, binding.character, now)
        .ok()?;
    // growth_welcome_current_read independently proved the whole own archive.
    // Keep ordinary retained Rev3 and the exact natural Lv2 confirmed Rev4.
    let revision = read
        .own_registration
        .get("Revision")
        .and_then(Value::as_i64);
    let retained = revision == Some(3)
        || (revision == Some(4)
            && (read.row.level == 2 || crate::growth_welcome_first::progressed(&read.row))
            && read
                .own_registration
                .get("AccelerationConfirmed")
                .and_then(Value::as_bool)
                == Some(true))
        || (!profile.is_closed() && read.observed_reward_archive(now).ok() == Some(true));
    if !retained
        || snapshot.revision != read.world_revision
        || snapshot.characters.as_slice() != std::slice::from_ref(&read.row)
        || snapshot
            .globals
            .get("BladeSong")
            .and_then(|b| b.get(&binding.account))
            != Some(&read.own_registration)
        || selected.id != read.row.id
        || selected.account_id != read.row.account_id
        || v.store
            .growth_welcome_current_read(&binding.account, binding.character, now)
            .ok()
            .as_ref()
            != Some(&read)
        || super::sole_ordinary_hero_owner(s, v, Some(snapshot)).as_ref() != Some(&binding)
        || capture_profile(v).as_ref() != Some(&profile)
    {
        return None;
    }
    Some(ReturnedWelcome {
        account: binding.account,
        peer: s.peer,
        endpoint: s.endpoint.clone(),
        read,
        profile,
        day,
    })
}
#[derive(Default)]
pub(super) struct State {
    login: Option<Login>,
    roster: Option<Roster>,
    welcome_receipt: Option<Box<KnownRosterDesignation>>,
    returned: Option<ReturnedWelcome>,
}

impl State {
    /// Call only after successful actual native C1 acknowledgement
    /// for the existing verified pending-auth owner. This is not a
    /// generic account/role creation or authorization.
    pub(super) fn observe_actual_login(&mut self, session: &Session, services: &Services) {
        self.retire();
        let Some(account) = current_account(session, services) else {
            return;
        };
        self.login = Some(Login {
            account: account.to_owned(),
            peer: session.peer,
            endpoint: session.endpoint.clone(),
        });
    }

    /// Only after the actual explicit ordinary C8 dispatcher returns
    /// from successful roster publication; never on an operator edit or
    /// a requested index. Only settled roles may resume with the event open.
    pub(super) fn observe_actual_roster(&mut self, session: &Session, services: &Services) {
        self.roster = None;
        let Some(login) = self.login.as_ref() else {
            return;
        };
        if !login.matches(session, services) {
            self.retire();
            return;
        }
        let Some(profile) = capture_profile(services) else {
            return;
        };
        let Some(row) = own_roster_row(session, &login.account) else {
            return;
        };
        let Some(day) = now_day(services) else {
            return;
        };
        // A confirmed character can return while the event remains open.
        // This path never produces a first-designation witness.
        let resumed = crate::growth_welcome_first::progressed(row);
        if !profile.is_closed() && !resumed {
            return;
        }
        let prior_zero = (|| {
            if resumed {
                return None;
            }
            let now = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
            if service_day(now).ok()? != day {
                return None;
            }
            let first = services
                .store
                .growth_roster_prior_zero_read(&login.account, row.id, now)
                .ok()?;
            if first.read.view.row != *row
                || !cached_matches(session, &first.read)
                || services
                    .store
                    .growth_roster_prior_zero_read(&login.account, row.id, now)
                    .ok()
                    .as_ref()
                    != Some(&first)
            {
                return None;
            }
            Some(first)
        })();
        if !login.matches(session, services)
            || capture_profile(services).as_ref() != Some(&profile)
            || now_day(services) != Some(day)
        {
            self.retire();
            return;
        }
        self.roster = Some(Roster {
            row: row.clone(),
            day,
            prior_zero,
        });
    }

    /// No packets or new fact. Invalid/mixed config or actual owner/phase
    /// retirement invalidates the earlier closed roster; a valid observed
    /// closed -> active operator change can preserve the same real roster.
    pub(super) fn observe_current(&mut self, session: &Session, services: &Services) {
        let Some(login) = self.login.as_ref() else {
            return;
        };
        if !login.matches(session, services) {
            self.retire();
            return;
        }
        if let Some(roster) = self.roster.as_ref()
            && (now_day(services) != Some(roster.day)
                || own_roster_row(session, &login.account) != Some(&roster.row)
                || capture_profile(services).is_none())
        {
            self.roster = None;
        }
    }

    pub(super) fn finish_retained_return(
        &mut self,
        s: &Session,
        v: &Services,
        marker: ReturnedWelcome,
    ) {
        if !marker.roster_current(s, v) {
            return;
        }
        let Some(now) = v
            .clock
            .unix_millis()
            .ok()
            .and_then(|n| i64::try_from(n / 1000).ok())
        else {
            return;
        };
        if v.store
            .growth_welcome_current_read(&marker.account, marker.read.row.id, now)
            .ok()
            .as_ref()
            == Some(&marker.read)
            && marker.roster_current(s, v)
        {
            self.returned = Some(marker);
        }
    }
    pub(super) fn capture_welcome_selection(
        &mut self,
        session: &Session,
        services: &Services,
        body: &[u8],
    ) -> Option<crate::growth_welcome_first::admission::Admission> {
        use crate::growth_welcome_first::admission::{Admission, SelectionOrigin};
        if body != [0, 0] {
            return None;
        }
        if let Some(marker) = self.returned.take() {
            if !marker.roster_current(session, services) {
                return None;
            }
            let profile = capture_profile(services)?;
            let now = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
            let read = services
                .store
                .growth_welcome_current_read(&marker.account, marker.read.row.id, now)
                .ok()?;
            if read != marker.read
                || services
                    .store
                    .growth_welcome_current_read(&marker.account, marker.read.row.id, now)
                    .ok()
                    .as_ref()
                    != Some(&read)
                || !marker.roster_current(session, services)
            {
                return None;
            }
            return Admission::compare_before_c4(
                body,
                &marker.account,
                &session.roster,
                session.selected.is_none(),
                (SelectionOrigin::ActualOwnedRetainedReturn, &profile),
                &read,
                now,
            )
            .ok()
            .flatten();
        }
        let login = self.login.as_ref()?;
        let roster = self.roster.as_ref()?;
        if !login.matches(session, services)
            || session.selected.is_some()
            || own_roster_row(session, &login.account) != Some(&roster.row)
            || now_day(services) != Some(roster.day)
        {
            return None;
        }
        let owner = login.account.clone();
        let role = roster.row.id;
        let profile = capture_profile(services)?;
        let now = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
        let read = services
            .store
            .growth_welcome_current_read(&owner, role, now)
            .ok()?;
        if services
            .store
            .growth_welcome_current_read(&owner, role, now)
            .ok()
            .as_ref()
            != Some(&read)
            || capture_profile(services).as_ref() != Some(&profile)
            || current_account(session, services) != Some(owner.as_str())
        {
            return None;
        }
        let receipt = self.take_welcome_receipt();
        let origin = if let Some(known) = receipt.as_ref() {
            SelectionOrigin::KnownFirstDesignation {
                known,
                actual_first_response_published: true,
            }
        } else if crate::growth_welcome_first::progressed(&read.row) {
            SelectionOrigin::ProgressedRoster
        } else {
            SelectionOrigin::ActualFreshClosedRoster
        };
        Admission::compare_before_c4(
            body,
            &owner,
            &session.roster,
            session.selected.is_none(),
            (origin, &profile),
            &read,
            now,
        )
        .ok()
        .flatten()
    }
    pub(super) fn take_welcome_receipt(&mut self) -> Option<Box<KnownRosterDesignation>> {
        self.welcome_receipt.take()
    }
    pub(super) fn retire(&mut self) {
        *self = Self::default();
    }
}

/// Ephemeral evidence for a future *separate* fresh indexed own read.
/// No write or positive response follows from it. Current exact profile
/// must be rechecked before and after any future known commit.
#[derive(Clone, PartialEq)]
pub(super) struct Evidence {
    pub(super) row: CharacterRecord,
    pub(super) day: i32,
    pub(super) profile: Observation,
}
pub(super) fn current_evidence(
    session: &Session,
    services: &Services,
    state: &State,
    request: &[u8],
) -> Option<Evidence> {
    exact_request(request)?;
    let login = state.login.as_ref()?;
    let roster = state.roster.as_ref()?;
    if !login.matches(session, services)
        || now_day(services) != Some(roster.day)
        || own_roster_row(session, &login.account) != Some(&roster.row)
    {
        return None;
    }
    let profile = capture_profile(services)?;
    if !login.matches(session, services)
        || now_day(services) != Some(roster.day)
        || own_roster_row(session, &login.account) != Some(&roster.row)
        || capture_profile(services).as_ref() != Some(&profile)
    {
        return None;
    }
    Some(Evidence {
        row: roster.row.clone(),
        day: roster.day,
        profile,
    })
}

/// Detached sealed first-only proposal. Future sole caller is actual class1
/// C681 after existing C1/C8 witnesses and under existing command gate.
/// Carries current actual owner/profile/day and exact fresh own SQL prior;
/// no caller-supplied time, desired record, recipient, or generic payload.
pub(crate) struct VerifiedRosterDesignation<'a> {
    session: &'a mut Session,
    services: &'a Services,
    state: &'a mut State,
    prior: RosterRead,
    evidence: Evidence,
    request: [u8; 16],
    _shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
    finalized: bool,
}
impl Drop for VerifiedRosterDesignation<'_> {
    fn drop(&mut self) {
        if !self.finalized {
            self.state.retire();
        }
    }
}

/// No writer authority is returned for repeat, closed, malformed or
/// invalid index. A future read-only source rejection/repeat path uses
/// its own actual current read; this only seals one new original image.
pub(super) fn seal_actual_first<'a>(
    session: &'a mut Session,
    services: &'a Services,
    state: &'a mut State,
    body: &[u8],
) -> io::Result<Option<VerifiedRosterDesignation<'a>>> {
    if exact_request(body) != Some(0) {
        return Ok(None);
    }
    let Some(evidence) = current_evidence(session, services, state, body) else {
        return Ok(None);
    };
    if evidence.profile.is_closed() {
        return Ok(None);
    }
    let shared = match services.auction.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("growth roster auction cache"));
        }
    };
    let pending = match services.pending_mail_headers.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("growth roster mail header cache"));
        }
    };
    if !pending.is_empty()
        || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
    {
        state.retire();
        return Ok(None);
    }
    let prior = match services
        .store
        .growth_roster_current_read(&evidence.row.account_id, evidence.row.id)
    {
        Ok(prior) => prior,
        Err(StoreError::RevisionConflict) => {
            state.retire();
            return Ok(None);
        }
        Err(error) => {
            state.retire();
            return Err(super::db(error));
        }
    };
    if prior.view.account != evidence.row.account_id
        || prior.view.row != evidence.row
        || prior.view.own_registration.is_some()
        || prior.view.own_cera.is_some()
        || session.owner_snapshot.as_ref().map(|s| s.revision) != Some(prior.view.revision)
        || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
    {
        state.retire();
        return Ok(None);
    }
    let request: [u8; 16] = body
        .try_into()
        .map_err(|_| super::db(StoreError::InvalidRecord))?;
    Ok(Some(VerifiedRosterDesignation {
        session,
        services,
        state,
        prior,
        evidence,
        request,
        _shared: shared,
        pending,
        finalized: false,
    }))
}

impl VerifiedRosterDesignation<'_> {
    pub(crate) fn prior(&self) -> &RosterRead {
        &self.prior
    }
    fn same_exact_current(&self) -> bool {
        self.pending.is_empty()
            && self.session.owner_snapshot.as_ref().map(|s| s.revision)
                == Some(self.prior.view.revision)
            && current_evidence(self.session, self.services, self.state, &self.request).as_ref()
                == Some(&self.evidence)
    }
    fn actual_now(&self) -> Result<i64, StoreError> {
        i64::try_from(
            self.services
                .clock
                .unix_millis()
                .map_err(|_| StoreError::Unavailable)?
                / 1000,
        )
        .map_err(|_| StoreError::InvalidRecord)
    }

    /// Only after exact current SQL world/document/indexed own locks.
    /// Uses real trusted host wall timestamp, derives source image from
    /// the exact prior, never accepts a desired registration from caller.
    pub(crate) fn locked_first(&self, locked: &RosterRead) -> Result<NewRegistration, StoreError> {
        if locked != &self.prior || !self.same_exact_current() {
            return Err(StoreError::RevisionConflict);
        }
        let now = self.actual_now()?;
        if service_day(now)? != self.evidence.day {
            return Err(StoreError::RevisionConflict);
        }
        let current = Context {
            view: &locked.view,
            roster: &self.session.roster,
            verified_account: self
                .session
                .account
                .as_deref()
                .ok_or(StoreError::RevisionConflict)?,
            observation: &self.evidence.profile,
            actual_character_list: true,
            actual_roster_sent: true,
            selected_none: self.session.selected.is_none(),
        };
        let Some(Plan::First(write)) = plan(&self.request, &current, now)? else {
            return Err(StoreError::RevisionConflict);
        };
        if !self.same_exact_current() {
            return Err(StoreError::RevisionConflict);
        }
        Ok(*write)
    }

    pub(crate) fn still_current(&self, write: &NewRegistration) -> Result<bool, StoreError> {
        let Some(at) = write.image().get("RegisteredAt").and_then(Value::as_i64) else {
            return Err(StoreError::InvalidRecord);
        };
        let now = self.actual_now()?;
        Ok(write.prior() == &self.prior.view
            && now >= at
            && service_day(now)? == self.evidence.day
            && self.same_exact_current())
    }

    /// Retain the actual closed-origin current roster witness only for
    /// explicit known server rejection rolled back successfully, with the
    /// complete exact source prior re-read and same current proof/time.
    /// Unknown or different durable state never authorizes a retry.
    pub(crate) fn finish_definite_rollback(
        &mut self,
        unchanged: &RosterRead,
        write: &NewRegistration,
    ) -> Result<bool, StoreError> {
        if unchanged != &self.prior || !self.still_current(write)? {
            return Ok(false);
        }
        self.finalized = true;
        Ok(true)
    }

    // Known actual source world commit must be adopted for the still same
    // current authenticated own roster regardless of a later operator
    // close/day change; never adopt into a displaced endpoint or a newer
    // mismatching world. No raw global reload: update exactly two own
    // already verified cache keys and the returned world revision.
    pub(crate) fn finish_known(&mut self, known: &KnownRosterDesignation) -> bool {
        let publish_before = self.same_exact_current();
        let owner = &self.evidence.row.account_id;
        let role = self.evidence.row.id;
        let saved = known.saved();
        let same_actor = |session: &Session, state: &State, services: &Services| {
            state
                .login
                .as_ref()
                .is_some_and(|login| login.matches(session, services))
                && own_roster_row(session, owner) == Some(&self.evidence.row)
        };
        let verified = same_actor(self.session, self.state, self.services)
            && saved.view.account == *owner
            && saved.view.row == self.evidence.row
            && saved.view.revision == self.prior.view.revision.checked_add(1).unwrap_or(0)
            && saved.view.own_cera == Some(0)
            && saved.view.own_registration.is_some()
            && self
                .services
                .store
                .growth_roster_current_read(owner, role)
                .ok()
                .as_ref()
                == Some(saved)
            && same_actor(self.session, self.state, self.services);
        let adopted = if verified {
            let (Some(snapshot), Some(registration)) = (
                self.session.owner_snapshot.as_mut(),
                saved.view.own_registration.as_ref(),
            ) else {
                self.state.retire();
                self.finalized = true;
                return false;
            };
            if snapshot.revision != self.prior.view.revision
                || snapshot.account.id != *owner
                || snapshot.characters.as_slice() != std::slice::from_ref(&self.evidence.row)
                || !snapshot
                    .globals
                    .get("BladeSong")
                    .and_then(Value::as_object)
                    .is_some_and(|m| m.is_empty())
                || !snapshot
                    .globals
                    .get("AccountCera")
                    .and_then(Value::as_object)
                    .is_some_and(|m| m.is_empty())
            {
                false
            } else {
                snapshot.globals["BladeSong"][owner.as_str()] = registration.clone();
                snapshot.globals["AccountCera"][owner.as_str()] = json!(0);
                snapshot.revision = saved.view.revision;
                true
            }
        } else {
            false
        };
        let can_publish = adopted
            && publish_before
            && current_evidence(self.session, self.services, self.state, &self.request).as_ref()
                == Some(&self.evidence);
        if !can_publish {
            self.state.retire();
        }
        self.finalized = true;
        can_publish
    }
}

pub(crate) struct VerifiedPriorZeroDesignation<'a> {
    session: &'a mut Session,
    services: &'a Services,
    state: &'a mut State,
    prior: PriorZeroRead,
    evidence: Evidence,
    request: [u8; 16],
    _shared: MutexGuard<'a, Option<JourneyDocument>>,
    pending: MutexGuard<'a, BTreeSet<(u16, String)>>,
    finalized: bool,
}
impl Drop for VerifiedPriorZeroDesignation<'_> {
    fn drop(&mut self) {
        if !self.finalized {
            self.state.retire();
        }
    }
}

/// No writer authority is returned for repeat, closed, malformed or
/// invalid index. A future read-only source rejection/repeat path uses
/// its own actual current read; this only seals one new original image.
pub(super) fn seal_actual_prior_zero<'a>(
    session: &'a mut Session,
    services: &'a Services,
    state: &'a mut State,
    body: &[u8],
) -> io::Result<Option<VerifiedPriorZeroDesignation<'a>>> {
    if exact_request(body) != Some(0) {
        return Ok(None);
    }
    let Some(evidence) = current_evidence(session, services, state, body) else {
        return Ok(None);
    };
    if evidence.profile.is_closed() {
        return Ok(None);
    }
    let shared = match services.auction.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("growth roster auction cache"));
        }
    };
    let pending = match services.pending_mail_headers.lock() {
        Ok(lock) => lock,
        Err(_) => {
            state.retire();
            return Err(io::Error::other("growth roster mail header cache"));
        }
    };
    if !pending.is_empty()
        || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
    {
        state.retire();
        return Ok(None);
    }
    let Some(sample) = state.roster.as_ref().and_then(|r| r.prior_zero.clone()) else {
        return Ok(None);
    };
    let now = i64::try_from(
        services
            .clock
            .unix_millis()
            .map_err(|_| super::db(StoreError::Unavailable))?
            / 1000,
    )
    .map_err(|_| super::db(StoreError::InvalidRecord))?;
    let prior = match services.store.growth_roster_prior_zero_read(
        &evidence.row.account_id,
        evidence.row.id,
        now,
    ) {
        Ok(p) => p,
        Err(StoreError::RevisionConflict) => {
            state.retire();
            return Ok(None);
        }
        Err(e) => {
            state.retire();
            return Err(super::db(e));
        }
    };
    if prior != sample
        || prior.adventure_day != evidence.day
        || prior.read.view.row != evidence.row
        || prior.read.view.own_registration.is_some()
        || prior.read.view.own_cera != Some(0)
        || !cached_matches(session, &prior.read)
        || services
            .store
            .growth_roster_prior_zero_read(&evidence.row.account_id, evidence.row.id, now)
            .ok()
            .as_ref()
            != Some(&prior)
        || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
    {
        state.retire();
        return Ok(None);
    }
    let request: [u8; 16] = body
        .try_into()
        .map_err(|_| super::db(StoreError::InvalidRecord))?;
    Ok(Some(VerifiedPriorZeroDesignation {
        session,
        services,
        state,
        prior,
        evidence,
        request,
        _shared: shared,
        pending,
        finalized: false,
    }))
}

impl VerifiedPriorZeroDesignation<'_> {
    pub(crate) fn prior(&self) -> &PriorZeroRead {
        &self.prior
    }
    fn same_exact_current(&self) -> bool {
        self.pending.is_empty()
            && self
                .state
                .roster
                .as_ref()
                .and_then(|r| r.prior_zero.as_ref())
                == Some(&self.prior)
            && cached_matches(self.session, &self.prior.read)
            && self.session.owner_snapshot.as_ref().map(|s| s.revision)
                == Some(self.prior.read.view.revision)
            && current_evidence(self.session, self.services, self.state, &self.request).as_ref()
                == Some(&self.evidence)
    }
    fn actual_now(&self) -> Result<i64, StoreError> {
        i64::try_from(
            self.services
                .clock
                .unix_millis()
                .map_err(|_| StoreError::Unavailable)?
                / 1000,
        )
        .map_err(|_| StoreError::InvalidRecord)
    }

    /// Only after exact current SQL world/document/indexed own locks.
    /// Uses real trusted host wall timestamp, derives source image from
    /// the exact prior, never accepts a desired registration from caller.
    pub(crate) fn locked_first(
        &self,
        locked: &PriorZeroRead,
    ) -> Result<NewRegistration, StoreError> {
        if locked != &self.prior || !self.same_exact_current() {
            return Err(StoreError::RevisionConflict);
        }
        let now = self.actual_now()?;
        if service_day(now)? != self.evidence.day {
            return Err(StoreError::RevisionConflict);
        }
        let current = Context {
            view: &locked.read.view,
            roster: &self.session.roster,
            verified_account: self
                .session
                .account
                .as_deref()
                .ok_or(StoreError::RevisionConflict)?,
            observation: &self.evidence.profile,
            actual_character_list: true,
            actual_roster_sent: true,
            selected_none: self.session.selected.is_none(),
        };
        let Some(Plan::First(write)) = plan_current_prior_zero(
            &self.request,
            &current,
            &CurrentPrior {
                view: &locked.read.view,
                world_digest: locked.world_digest(),
                actual_own_adventure_day: locked.adventure_day,
                actual_own_adventure_days: locked.adventure_days,
            },
            now,
        )?
        else {
            return Err(StoreError::RevisionConflict);
        };
        if !self.same_exact_current() {
            return Err(StoreError::RevisionConflict);
        }
        Ok(*write)
    }

    pub(crate) fn still_current(&self, write: &NewRegistration) -> Result<bool, StoreError> {
        let Some(at) = write.image().get("RegisteredAt").and_then(Value::as_i64) else {
            return Err(StoreError::InvalidRecord);
        };
        let now = self.actual_now()?;
        Ok(write.prior() == &self.prior.read.view
            && now >= at
            && service_day(now)? == self.evidence.day
            && self.same_exact_current())
    }

    // Known actual source world commit must be adopted for the still same
    // current authenticated own roster regardless of a later operator
    // close/day change; never adopt into a displaced endpoint or a newer
    // mismatching world. No raw global reload: update exactly two own
    // already verified cache keys and the returned world revision.
    pub(crate) fn finish_known(&mut self, known: &KnownRosterDesignation) -> bool {
        let publish_before = self.same_exact_current();
        let owner = &self.evidence.row.account_id;
        let role = self.evidence.row.id;
        let saved = known.saved();
        let same_actor = |session: &Session, state: &State, services: &Services| {
            state
                .login
                .as_ref()
                .is_some_and(|login| login.matches(session, services))
                && own_roster_row(session, owner) == Some(&self.evidence.row)
        };
        let verified = same_actor(self.session, self.state, self.services)
            && saved.view.account == *owner
            && saved.view.row == self.evidence.row
            && saved.view.revision == self.prior.read.view.revision.checked_add(1).unwrap_or(0)
            && saved.view.own_cera == Some(0)
            && saved.view.own_registration.is_some()
            && self
                .services
                .store
                .growth_roster_current_read(owner, role)
                .ok()
                .as_ref()
                == Some(saved)
            && same_actor(self.session, self.state, self.services);
        let adopted = if verified {
            let (Some(snapshot), Some(registration)) = (
                self.session.owner_snapshot.as_mut(),
                saved.view.own_registration.as_ref(),
            ) else {
                self.state.retire();
                self.finalized = true;
                return false;
            };
            if snapshot.revision != self.prior.read.view.revision
                || snapshot.account.id != *owner
                || snapshot.characters.as_slice() != std::slice::from_ref(&self.evidence.row)
                || !snapshot
                    .globals
                    .get("BladeSong")
                    .and_then(Value::as_object)
                    .is_some_and(|m| m.is_empty())
                || !snapshot
                    .globals
                    .get("AccountCera")
                    .and_then(Value::as_object)
                    .is_some_and(|m| {
                        m.len() == 1 && m.get(owner.as_str()).and_then(Value::as_i64) == Some(0)
                    })
            {
                false
            } else {
                snapshot.globals["BladeSong"][owner.as_str()] = registration.clone();
                snapshot.revision = saved.view.revision;
                true
            }
        } else {
            false
        };
        if adopted && let Some(roster) = self.state.roster.as_mut() {
            roster.prior_zero = None;
        }
        let can_publish = adopted
            && publish_before
            && current_evidence(self.session, self.services, self.state, &self.request).as_ref()
                == Some(&self.evidence);
        if !can_publish {
            self.state.retire();
        }
        self.finalized = true;
        can_publish
    }
}

// A032 only. Read-only closed/invalid/repeated original responses need the
// same actual CharacterList witness and complete fresh indexed own prior,
// not the first-only writer token. Disjoint lock scopes avoid re-locking
// the auction/pending mutexes when sealing a true first request.
fn cached_matches(session: &Session, prior: &RosterRead) -> bool {
    let view = &prior.view;
    let Some(snapshot) = session.owner_snapshot.as_ref() else {
        return false;
    };
    let (Some(blade), Some(cera)) = (
        snapshot.globals.get("BladeSong").and_then(Value::as_object),
        snapshot
            .globals
            .get("AccountCera")
            .and_then(Value::as_object),
    ) else {
        return false;
    };
    snapshot.revision == view.revision
        && snapshot.account.id == view.account
        && snapshot.characters.as_slice() == std::slice::from_ref(&view.row)
        && blade.len() == usize::from(view.own_registration.is_some())
        && blade.get(&view.account) == view.own_registration.as_ref()
        && cera.len() == usize::from(view.own_cera.is_some())
        && cera.get(&view.account).and_then(Value::as_i64) == view.own_cera
}

fn current_plan(
    session: &Session,
    services: &Services,
    evidence: &Evidence,
    prior: &RosterRead,
    body: &[u8],
) -> Result<Option<Plan>, StoreError> {
    if !cached_matches(session, prior) || prior.view.row != evidence.row {
        return Ok(None);
    }
    let now = i64::try_from(
        services
            .clock
            .unix_millis()
            .map_err(|_| StoreError::Unavailable)?
            / 1000,
    )
    .map_err(|_| StoreError::InvalidRecord)?;
    if service_day(now)? != evidence.day {
        return Ok(None);
    }
    plan(
        body,
        &Context {
            view: &prior.view,
            roster: &session.roster,
            verified_account: session
                .account
                .as_deref()
                .ok_or(StoreError::RevisionConflict)?,
            observation: &evidence.profile,
            actual_character_list: true,
            actual_roster_sent: true,
            selected_none: session.selected.is_none(),
        },
        now,
    )
}

fn publish_prior_zero_reply(
    writer: &mut SharedWriter,
    success: bool,
    initial_level: u16,
) -> io::Result<()> {
    for packet in crate::growth_roster_designation::reply_for_initial_level(success, initial_level)
    {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}

fn publish_reply(writer: &mut SharedWriter, success: bool) -> io::Result<()> {
    for packet in reply(success) {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}

/// Called only by exact class1 C681 (368,1,index,0) before generic post
/// hooks under the existing command gate. The sole positive mutation is
/// the first real source-proven designated role. No other growth route.
pub(super) fn try_request(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
    body: &[u8],
) -> io::Result<bool> {
    if !matches!(exact_request(body), Some(0 | 1 | u32::MAX)) {
        return Ok(false);
    }
    if exact_request(body) == Some(0)
        && state
            .roster
            .as_ref()
            .is_some_and(|r| r.prior_zero.is_some())
    {
        let Some(opaque) = seal_actual_prior_zero(session, services, state, body)? else {
            return Ok(false);
        };
        match services.store.commit_growth_roster_existing_zero(opaque) {
            Ok(RosterWriteOutcome::Committed(known)) => {
                if known.current() {
                    let initial_level = u16::from(known.saved().view.row.level);
                    publish_prior_zero_reply(writer, true, initial_level)?;
                    if crate::growth_roster_designation::supported_designation_role(
                        &known.saved().view.row,
                    ) {
                        state.welcome_receipt = Some(known);
                    }
                }
            }
            Ok(RosterWriteOutcome::DefiniteRollback) => publish_reply(writer, false)?,
            Err(StoreError::RevisionConflict) => return Ok(false),
            Err(e) => return Err(super::db(e)),
        }
        return Ok(true);
    }
    let Some(evidence) = current_evidence(session, services, state, body) else {
        return Ok(false);
    };
    {
        let _shared = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("growth roster auction cache"))?;
        let pending = services
            .pending_mail_headers
            .lock()
            .map_err(|_| io::Error::other("growth roster mail header cache"))?;
        if !pending.is_empty()
            || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
        {
            state.retire();
            return Ok(false);
        }
        let prior = match services
            .store
            .growth_roster_current_read(&evidence.row.account_id, evidence.row.id)
        {
            Ok(prior) => prior,
            Err(StoreError::RevisionConflict) => {
                state.retire();
                return Ok(false);
            }
            Err(error) => {
                state.retire();
                return Err(super::db(error));
            }
        };
        let Some(expected) =
            current_plan(session, services, &evidence, &prior, body).map_err(super::db)?
        else {
            state.retire();
            return Ok(false);
        };
        if current_evidence(session, services, state, body).as_ref() != Some(&evidence) {
            state.retire();
            return Ok(false);
        }
        if !matches!(expected, Plan::First(_)) {
            let fresh = match services
                .store
                .growth_roster_current_read(&evidence.row.account_id, evidence.row.id)
            {
                Ok(fresh) => fresh,
                Err(StoreError::RevisionConflict) => {
                    state.retire();
                    return Ok(false);
                }
                Err(error) => {
                    state.retire();
                    return Err(super::db(error));
                }
            };
            if fresh != prior
                || current_plan(session, services, &evidence, &fresh, body)
                    .map_err(super::db)?
                    .as_ref()
                    != Some(&expected)
                || current_evidence(session, services, state, body).as_ref() != Some(&evidence)
            {
                state.retire();
                return Ok(false);
            }
            publish_reply(writer, matches!(expected, Plan::Existing))?;
            return Ok(true);
        }
    }
    let Some(opaque) = seal_actual_first(session, services, state, body)? else {
        return Ok(false);
    };
    match services.store.commit_growth_roster_first(opaque) {
        Ok(RosterWriteOutcome::Committed(known)) => {
            if known.current() {
                publish_reply(writer, true)?;
            }
        }
        Ok(RosterWriteOutcome::DefiniteRollback) => publish_reply(writer, false)?,
        Err(StoreError::RevisionConflict) => return Ok(false),
        Err(error) => return Err(super::db(error)),
    }
    Ok(true)
}
