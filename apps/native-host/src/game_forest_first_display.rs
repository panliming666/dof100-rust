//! A127 exact current-owner first display only: actual C4/C1715 source
//! observation and one canonical Forest document initialization. No entry,
//! stage, reward, chance spend, other activity or generic visibility gate.
//! Real source #670: ordinary current owner closed C4/ready, one-sided
//! views, pair first document only, same-day readback. Existing A136 owner
//! and selection guards retained; generic visibility is not expanded.
//! Initial proposal is private to the genuine current ready source sequence.
use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    forest_first_display::{self, FirstDisplayImage},
    forest_first_display_profile::{Kind, Observed},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, PeerEndpoint, SharedWriter},
    store::{JourneyDocument, StoreError, forest_display_evidence::ForestEvidence},
};
use dof100_wire::MessageKey;
use flate2::{Compression, write::ZlibEncoder};
use std::{
    fs::File,
    io::{self, Read, Write},
    sync::Arc,
};

const CONFIG_LIMIT: u64 = 1_048_576;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Profile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    kind: Kind,
}

impl Profile {
    pub(super) fn matches_view(&self, view: &LiveActivityView) -> bool {
        &self.live == view
    }
}

pub(super) fn capture_profile(services: &Services) -> Option<Profile> {
    let live = services.journey_schedule.refresh().ok()?;
    let path = services.activity_file.as_ref()?;
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > CONFIG_LIMIT
        || crate::journey_schedule::JourneySchedule::from_shared_json(&text)
            .ok()
            .as_ref()
            != Some(&live.schedule)
        || services.journey_schedule.refresh().ok()? != live
    {
        return None;
    }
    let raw = ActivitySnapshot::parse(&text).ok()?;
    let kind = Kind::from_exact_profile(&raw, &live)?;
    Some(Profile { raw, live, kind })
}

#[derive(Clone, PartialEq, Eq)]
struct Identity {
    binding: OwnerBinding,
    day: i32,
}

struct FreshAuth {
    peer: u32,
    endpoint: Arc<PeerEndpoint>,
    account: String,
}

impl FreshAuth {
    fn matches(&self, session: &Session) -> bool {
        self.peer == session.peer
            && Arc::ptr_eq(&self.endpoint, &session.endpoint)
            && session.account.as_deref() == Some(self.account.as_str())
            && session.verified_mac.is_some()
            && !session.channel_reconnect
            && !session.rejected
    }
}

#[derive(Default)]
pub(super) struct State {
    auth_observed: bool,
    fresh: Option<FreshAuth>,
    pending: Option<(u16, Profile, FreshAuth)>,
    closed_selection: Option<(Identity, Profile)>,
    // Future exact pair postbinding only; no initial document authority.
    paired_selection: Option<(Identity, Profile)>,
    paired_published: Option<(Identity, Profile)>,
    ready: Option<Identity>,
    phase: Observed,
    last_seen: Option<Profile>,
}

impl State {
    pub(super) fn observe_authenticated(&mut self, session: &Session) {
        if self.auth_observed {
            return;
        }
        self.auth_observed = true;
        if session.selected.is_none()
            && session.verified_mac.is_some()
            && !session.channel_reconnect
            && !session.rejected
            && let Some(account) = session.account.clone().filter(|owner| !owner.is_empty())
        {
            self.fresh = Some(FreshAuth {
                peer: session.peer,
                endpoint: session.endpoint.clone(),
                account,
            });
        }
    }

    pub(super) fn tracking(&self) -> bool {
        self.fresh.is_some()
            || self.pending.is_some()
            || self.closed_selection.is_some()
            || self.paired_selection.is_some()
            || self.paired_published.is_some()
            || self.ready.is_some()
    }

    pub(super) fn capture_selection(&self, services: &Services) -> Option<Profile> {
        self.fresh.as_ref()?;
        capture_profile(services)
    }

    fn selection_marker(&self, session: &Session, id: u16, profile: &Profile) -> bool {
        self.fresh
            .as_ref()
            .is_some_and(|fresh| fresh.matches(session))
            || self
                .pending
                .as_ref()
                .is_some_and(|(target, captured, fresh)| {
                    *target == id && captured == profile && fresh.matches(session)
                })
    }

    /// Only actual successful staged C4 and captured profile. The same
    /// connection cannot recover a consumed fresh-auth marker.
    pub(super) fn completed_selection(&mut self, id: u16, profile: Option<Profile>) {
        let fresh = self.fresh.take();
        self.retire();
        self.last_seen = profile.clone();
        self.pending = fresh
            .zip(profile.filter(|p| matches!(p.kind, Kind::Closed | Kind::Pair)))
            .map(|(fresh, profile)| (id, profile, fresh));
    }

    pub(super) fn retire(&mut self) {
        let observed = self.auth_observed;
        *self = Self::default();
        self.auth_observed = observed;
    }

    pub(super) fn observe_profile(&mut self, profile: Option<&Profile>) {
        let Some(profile) = profile else {
            self.retire();
            return;
        };
        if self.last_seen.as_ref().is_some_and(|prior| {
            profile.live.generation < prior.live.generation
                || profile.live.generation > prior.live.generation.saturating_add(1)
                || profile.raw.revision < prior.raw.revision
                || profile.raw.revision > prior.raw.revision.saturating_add(1)
                || (profile.live.generation == prior.live.generation && profile != prior)
                || (profile.raw.revision == prior.raw.revision && profile.raw != prior.raw)
        }) {
            self.retire();
            return;
        }
        self.last_seen = Some(profile.clone());
        let profile = Some(profile);
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, old, _)| Some(old) != profile)
        {
            self.pending = None;
        }
        if self
            .closed_selection
            .as_ref()
            .is_some_and(|(_, old)| Some(old) != profile)
        {
            self.closed_selection = None;
        }
        if self
            .paired_selection
            .as_ref()
            .is_some_and(|(_, old)| Some(old) != profile)
        {
            self.paired_selection = None;
        }
        if self
            .paired_published
            .as_ref()
            .is_some_and(|(_, old)| Some(old) != profile)
        {
            self.paired_published = None;
        }
    }
}

fn owner(session: &Session, services: &Services, selection: bool) -> Option<OwnerBinding> {
    let row = session.selected.as_ref()?;
    let room = &session.room_runtime;
    let snapshot = session.owner_snapshot.as_ref()?;
    if session.verified_mac.is_none()
        || (selection && session.town_login_ready_since.is_none())
        || (!selection && session.entry_quest_pending)
        || !room.backpack_init_sent
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.pending_story_walk.is_some()
        || room.channel_entry_area_pending
        || room.settlement_started
        || room.settlement_published
        || room.siroco_chain_quest != 0
        || room.wisdom.is_some()
        || room.active_dungeon_route.is_some()
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()?
            .get("grow_type")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        || snapshot.account.id != row.account_id
        || snapshot.characters.len() != 1
    {
        return None;
    }
    let physical = &snapshot.characters[0];
    if physical.id != row.id
        || physical.account_id != row.account_id
        || (physical != row
            && crate::selection_switch::source_selected_runtime(snapshot, physical)
                .ok()
                .as_ref()
                != Some(row))
    {
        return None;
    }
    // Existing actual authenticated selected-owner registry and sole endpoint.
    // This cached selected physical scope was established by real C4.
    let binding = super::sole_ordinary_hero_owner(session, services, Some(snapshot))?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    Some(binding)
}

fn day(services: &Services) -> Option<i32> {
    let seconds = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
    crate::journey::service_day(seconds).ok().filter(|d| *d > 0)
}

fn identity(session: &Session, services: &Services, selection: bool) -> Option<Identity> {
    Some(Identity {
        binding: owner(session, services, selection)?,
        day: day(services)?,
    })
}

fn current(
    session: &Session,
    services: &Services,
    profile: &Profile,
    owner: &Identity,
    selection: bool,
) -> bool {
    identity(session, services, selection).as_ref() == Some(owner)
        && capture_profile(services).as_ref() == Some(profile)
}

/// Future actual completed C4 postbinding observation only, not publication.
pub(super) fn observe_selection(session: &Session, services: &Services, state: &mut State) {
    let Some((id, profile, fresh)) = state.pending.take() else {
        return;
    };
    let Some(who) = identity(session, services, true) else {
        return;
    };
    if !fresh.matches(session)
        || session.selected.as_ref().map(|row| row.id) != Some(id)
        || !current(session, services, &profile, &who, true)
    {
        return;
    }
    match profile.kind {
        Kind::Closed => state.closed_selection = Some((who, profile)),
        Kind::Pair => state.paired_selection = Some((who, profile)),
        _ => {}
    }
}

/// Future actual C1715 completion observation. No packet or grant here.
/// A pair-active C4 must never become a closed-ready mutation baseline.
pub(super) fn observe_closed_ready(session: &Session, services: &Services, state: &mut State) {
    let Some((who, profile)) = state.closed_selection.take() else {
        return;
    };
    if profile.kind == Kind::Closed
        && state.last_seen.as_ref() == Some(&profile)
        && current(session, services, &profile, &who, false)
        && encode_visibility(Kind::Closed)
            .is_some_and(|body| !session.live_activity.display_changed(&body))
    {
        state.ready = Some(who);
        state.phase = Observed::ClosedReady;
    }
}

// Nonserializable observation only: no commit methods or publish methods.
pub(super) struct ViewProof {
    who: Identity,
    profile: Profile,
    before: Observed,
    after: Observed,
    encoded_visibility: Vec<u8>,
    needs_visibility: bool,
}

impl ViewProof {
    pub(super) fn visibility_body(&self) -> Option<&[u8]> {
        self.needs_visibility
            .then_some(self.encoded_visibility.as_slice())
    }
}

/// Future actual C1715 after ready; only the exact sequence on this selected
/// current sole owner, no inferred prior state from packet content.
pub(super) fn prepare_view(
    session: &Session,
    services: &Services,
    state: &State,
) -> Option<ViewProof> {
    let profile = capture_profile(services)?;
    let who = identity(session, services, false)?;
    if state.ready.as_ref() != Some(&who)
        || state.last_seen.as_ref() != Some(&profile)
        || !current(session, services, &profile, &who, false)
    {
        return None;
    }
    let before = state.phase;
    let after = before.expected_next(profile.kind)?;
    let encoded_visibility = encode_visibility(profile.kind)?;
    let needs_visibility = session.live_activity.display_changed(&encoded_visibility);
    if before != after && !needs_visibility {
        return None;
    }
    Some(ViewProof {
        who,
        profile,
        before,
        after,
        encoded_visibility,
        needs_visibility,
    })
}

fn encode_visibility(kind: Kind) -> Option<Vec<u8>> {
    // The ordinary C4 publishes the established inactive wire image.
    // Equal decoded rows may have different DEFLATE bytes; use the same
    // existing marker for closed readiness and closing, never infer readiness
    // from a separately compressed image.
    if kind == Kind::Closed {
        return crate::live_activity_schedule::visibility_body(
            &crate::journey_schedule::JourneySchedule::default(),
        )
        .ok();
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&kind.source_visibility()).ok()?;
    encoder.finish().ok()
}

/// Read-only public visibility metadata candidate for the existing actual
/// staged C4 N108 packet. Like the narrow A091 existing pattern, this is not a
/// postbinding current-ready witness. Only exact persisted same-day pair
/// data may replace that existing packet body; never add a second N108 or
/// mint an initial document. Actual completed C4 rechecks independently.
pub(super) fn selection_visibility(
    session: &Session,
    services: &Services,
    captured: Option<&Profile>,
    snapshot: &crate::store::NativeAccountSnapshot,
) -> Option<Vec<u8>> {
    let profile = captured?;
    if profile.kind != Kind::Pair
        || capture_profile(services).as_ref() != Some(profile)
        || session.verified_mac.is_none()
        || session.account.as_deref() != Some(snapshot.account.id.as_str())
        || snapshot.characters.len() != 1
    {
        return None;
    }
    let row = &snapshot.characters[0];
    let selected = session.selected.as_ref()?;
    if !session
        .forest_first_display
        .selection_marker(session, row.id, profile)
        || row.id == 0
        || row.id != selected.id
        || row.account_id != snapshot.account.id
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()?
            .get("grow_type")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        || (row != selected
            && crate::selection_switch::source_selected_runtime(snapshot, row)
                .ok()
                .as_ref()
                != Some(selected))
    {
        return None;
    }
    let day = day(services)?;
    let prior = services
        .store
        .forest_display_evidence(snapshot, &row.account_id, row.id, day)
        .ok()?;
    if forest_first_display::image(prior.document(), prior.owner(), day, true, true).ok()??
        != FirstDisplayImage::SameDay
        || capture_profile(services).as_ref() != Some(profile)
        || services
            .store
            .forest_display_evidence(snapshot, &row.account_id, row.id, day)
            .ok()
            .as_ref()
            != Some(&prior)
    {
        return None;
    }
    encode_visibility(Kind::Pair)
}

/// Opaque observation of the actual existing live N108 publication marker.
/// Future actual sender must first successfully write the one planned body
/// and update the existing live_activity display marker; this candidate
/// itself cannot send. A transition needing a different source body
/// cannot proceed unless that exact existing marker has been updated.
pub(super) struct VisibleProof {
    view: ViewProof,
}

pub(super) fn confirm_visibility(
    session: &Session,
    services: &Services,
    state: &State,
    proof: ViewProof,
) -> Option<VisibleProof> {
    if state.phase != proof.before
        || state.ready.as_ref() != Some(&proof.who)
        || state.last_seen.as_ref() != Some(&proof.profile)
        || !current(session, services, &proof.profile, &proof.who, false)
        || session
            .live_activity
            .display_changed(&proof.encoded_visibility)
        || (proof.before != proof.after && !proof.needs_visibility)
    {
        return None;
    }
    Some(VisibleProof { view: proof })
}

/// No panel or doc operation for either one-sided profile or closed view.
/// Future current real sender may advance only this private source
/// observed sequence after successful exact visibility publication.
pub(super) fn finish_visibility_only(
    session: &Session,
    services: &Services,
    state: &mut State,
    proof: VisibleProof,
) -> bool {
    let view = proof.view;
    if view.profile.kind == Kind::Pair
        || state.phase != view.before
        || state.ready.as_ref() != Some(&view.who)
        || !current(session, services, &view.profile, &view.who, false)
    {
        return false;
    }
    state.phase = view.after;
    true
}

// Narrow same-owner SQL-side digest and typed/indexed canonical evidence.
// No account hash, raw world/role, arbitrary doc, or fallback account query.
fn own_evidence(
    session: &Session,
    services: &Services,
    who: &Identity,
    selection: bool,
) -> Option<ForestEvidence> {
    if identity(session, services, selection).as_ref() != Some(who) {
        return None;
    }
    let row = session.selected.as_ref()?;
    let cached = session.owner_snapshot.as_ref()?;
    services
        .store
        .forest_display_evidence(cached, &row.account_id, row.id, who.day)
        .ok()
}

/// Opaque future first-display proposal. Private fields are constructed
/// only from the current selected endpoint, actual observed source phase,
/// exact profile/day and two equal dedicated SQL evidence reads. This is
/// not a generic document write or activity/action entitlement.
struct CurrentForestDisplay<'a> {
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    visible: &'a VisibleProof,
}

impl CurrentForestDisplay<'_> {
    fn still_current(&self) -> bool {
        let proof = &self.visible.view;
        proof.profile.kind == Kind::Pair
            && proof.needs_visibility
            && proof.before == Observed::ForestOnly
            && proof.after == Observed::FirstPairPublished
            && self.state.phase == proof.before
            && self.state.ready.as_ref() == Some(&proof.who)
            && self.state.last_seen.as_ref() == Some(&proof.profile)
            && !self
                .session
                .live_activity
                .display_changed(&proof.encoded_visibility)
            && current(
                self.session,
                self.services,
                &proof.profile,
                &proof.who,
                false,
            )
    }
}

pub(crate) struct ForestDisplayWrite<'a> {
    current: CurrentForestDisplay<'a>,
    evidence: ForestEvidence,
    day: i32,
    next: serde_json::Value,
}

pub(crate) struct ForestDisplayWriteParts<'a> {
    current: CurrentForestDisplay<'a>,
    pub(crate) evidence: ForestEvidence,
    pub(crate) day: i32,
    pub(crate) next: serde_json::Value,
}

impl ForestDisplayWriteParts<'_> {
    /// Recheck the actual selected session/profile/source phase without SQL.
    pub(crate) fn still_current(&self) -> bool {
        self.current.still_current()
    }
}

impl<'a> ForestDisplayWrite<'a> {
    pub(super) fn expectation(&self) -> Option<CommitExpectation> {
        Some(CommitExpectation {
            prior: self.evidence.clone(),
            next: self.next.clone(),
            revision: self.evidence.document().revision.checked_add(1)?,
        })
    }

    pub(crate) fn into_parts(self) -> ForestDisplayWriteParts<'a> {
        ForestDisplayWriteParts {
            current: self.current,
            evidence: self.evidence,
            day: self.day,
            next: self.next,
        }
    }
}

/// Future actual C1715 path only, after the earlier ordinary closed-ready
/// source observations. This detached proposal does not call SQL commit,
/// publish a packet or advance phase. No positive initial proposal may
/// be minted from fresh pair C4, existing same-day data or a client input.
pub(super) fn prepare_first_write<'a>(
    session: &'a Session,
    services: &'a Services,
    state: &'a State,
    visible: &'a VisibleProof,
) -> Option<ForestDisplayWrite<'a>> {
    let proof = &visible.view;
    if proof.profile.kind != Kind::Pair
        || !proof.needs_visibility
        || proof.before != Observed::ForestOnly
        || proof.after != Observed::FirstPairPublished
        || state.phase != proof.before
        || state.ready.as_ref() != Some(&proof.who)
        || state.last_seen.as_ref() != Some(&proof.profile)
        || !current(session, services, &proof.profile, &proof.who, false)
    {
        return None;
    }
    let prior = own_evidence(session, services, &proof.who, false)?;
    let FirstDisplayImage::Initial(next) =
        forest_first_display::image(prior.document(), prior.owner(), proof.who.day, true, true)
            .ok()??
    else {
        return None;
    };
    if !current(session, services, &proof.profile, &proof.who, false)
        || own_evidence(session, services, &proof.who, false).as_ref() != Some(&prior)
    {
        return None;
    }
    Some(ForestDisplayWrite {
        current: CurrentForestDisplay {
            session,
            services,
            state,
            visible,
        },
        evidence: prior,
        day: proof.who.day,
        next,
    })
}

/// Future actual writer must adopt a definite known SQL document result
/// into its existing held auction cache before this check. Unknown commit
/// or transport failure never retries or confirms the source phase.
pub(super) struct CommitExpectation {
    prior: ForestEvidence,
    next: serde_json::Value,
    revision: i64,
}

// The private panel plan cannot authorize writes. It can only be prepared
// after the known commit has been adopted or exact same-day read verified.
// Actual N2162 send and phase completion remain deliberately unregistered.
pub(super) struct PanelPlan {
    body: [u8; 24],
}

impl PanelPlan {
    pub(super) fn body(&self) -> &[u8; 24] {
        &self.body
    }
}

pub(super) fn verify_known_commit(
    session: &Session,
    services: &Services,
    state: &State,
    visible: &VisibleProof,
    expected: &CommitExpectation,
    committed: &crate::store::JourneyDocument,
    actual_cache: &Option<crate::store::JourneyDocument>,
) -> Option<PanelPlan> {
    let view = &visible.view;
    if view.profile.kind != Kind::Pair
        || !view.needs_visibility
        || view.before != Observed::ForestOnly
        || view.after != Observed::FirstPairPublished
        || state.phase != view.before
        || state.ready.as_ref() != Some(&view.who)
        || !current(session, services, &view.profile, &view.who, false)
        || session
            .live_activity
            .display_changed(&view.encoded_visibility)
        || committed.revision != expected.revision
        || committed.document.as_ref() != Some(&expected.next)
        || actual_cache.as_ref() != Some(committed)
    {
        return None;
    }
    let current_evidence = own_evidence(session, services, &view.who, false)?;
    if !expected.prior.same_physical(&current_evidence)
        || current_evidence.document() != committed
        || forest_first_display::image(
            current_evidence.document(),
            current_evidence.owner(),
            view.who.day,
            true,
            true,
        )
        .ok()??
            != FirstDisplayImage::SameDay
        || !current(session, services, &view.profile, &view.who, false)
        || own_evidence(session, services, &view.who, false).as_ref() != Some(&current_evidence)
    {
        return None;
    }
    Some(PanelPlan {
        body: forest_first_display::first_body(),
    })
}

/// Reopened pair and same-day retained read only. Unchanged pair repeat
/// deliberately has no panel. The future actual sender must complete
/// source phase only after successful wire output.
pub(super) fn compare_reopened_pair(
    session: &Session,
    services: &Services,
    visible: &VisibleProof,
    cache: &Option<JourneyDocument>,
) -> Option<PanelPlan> {
    let view = &visible.view;
    if !view.needs_visibility
        || view.before != Observed::BrokenAfterPair
        || view.profile.kind != Kind::Pair
        || !current(session, services, &view.profile, &view.who, false)
    {
        return None;
    }
    let prior = own_evidence(session, services, &view.who, false)?;
    if !cache_equal(prior.document(), cache)
        || forest_first_display::image(prior.document(), prior.owner(), view.who.day, true, true)
            .ok()??
            != FirstDisplayImage::SameDay
        || !current(session, services, &view.profile, &view.who, false)
        || own_evidence(session, services, &view.who, false).as_ref() != Some(&prior)
    {
        return None;
    }
    Some(PanelPlan {
        body: forest_first_display::first_body(),
    })
}

/// A future fresh successful actual C4 paired profile may only compare an
/// already persisted exact same-day image. No new owner authorization or
/// initial document. This remains read-only and emits no packet.
fn compare_paired_reselect(
    session: &Session,
    services: &Services,
    state: &State,
    cache: &Option<JourneyDocument>,
) -> bool {
    let Some((who, profile)) = &state.paired_selection else {
        return false;
    };
    if profile.kind != Kind::Pair || !current(session, services, profile, who, true) {
        return false;
    }
    let Some(prior) = own_evidence(session, services, who, true) else {
        return false;
    };
    cache_equal(prior.document(), cache)
        && forest_first_display::image(prior.document(), prior.owner(), who.day, true, true)
            .ok()
            .flatten()
            .is_some_and(|image| image == FirstDisplayImage::SameDay)
        && current(session, services, profile, who, true)
        && own_evidence(session, services, who, true).as_ref() == Some(&prior)
}

fn cache_equal(saved: &JourneyDocument, cache: &Option<JourneyDocument>) -> bool {
    cache.as_ref().is_none_or(|cached| {
        cached == saved
            || (saved.revision == 0
                && saved.document.is_none()
                && cached.revision == 0
                && cached.document.as_ref() == Some(&crate::mailbox::default_document()))
    })
}

fn send_panel(writer: &mut SharedWriter, body: &[u8; 24]) -> io::Result<()> {
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2162,
        },
        body,
        false,
    )
}

/// True actual completed C4 postbinding. Existing N108 was already
/// published at its ordinary slot. The only extra source response is a
/// retained exact same-day panel, never an initial document write.
pub(super) fn publish_selection(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &mut State,
) -> io::Result<()> {
    observe_selection(session, services, state);
    let Some((who, profile)) = state.paired_selection.clone() else {
        return Ok(());
    };
    let Some(expected_visibility) = encode_visibility(Kind::Pair) else {
        state.retire();
        return Ok(());
    };
    if session.live_activity.display_changed(&expected_visibility) {
        state.retire();
        return Ok(());
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("forest auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("forest mail header cache"))?;
    if !pending.is_empty() || !compare_paired_reselect(session, services, state, &shared) {
        state.retire();
        return Ok(());
    }
    send_panel(writer, &forest_first_display::first_body())?;
    if current(session, services, &profile, &who, true) {
        state.paired_selection = None;
        state.paired_published = Some((who, profile));
    } else {
        state.retire();
    }
    Ok(())
}

/// Actual existing current owner C1715 after its ordinary ACK and ready
/// effects. On valid source pair scope the changed N108 must be sent
/// before one initial document save and N2162. Other scopes preserve
/// existing A136/generic publication; no entry or command authority.
pub(super) fn publish_ready(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    state: &mut State,
) -> io::Result<bool> {
    let Some(profile) = capture_profile(services) else {
        state.observe_profile(None);
        return Ok(false);
    };
    state.observe_profile(Some(&profile));
    observe_closed_ready(session, services, state);
    if let Some((who, prior)) = state.paired_published.take() {
        if prior == profile
            && profile.kind == Kind::Pair
            && current(session, services, &profile, &who, false)
        {
            state.ready = Some(who);
            state.phase = Observed::FirstPairPublished;
        } else {
            state.retire();
        }
    }
    let Some(proof) = prepare_view(session, services, state) else {
        if state.ready.is_some() {
            state.retire();
        }
        return Ok(false);
    };
    // Closed-only initial readiness still lets the established A136
    // route observe its own separate baseline and generic visibility.
    if proof.profile.kind == Kind::Closed && !proof.needs_visibility {
        return Ok(false);
    }
    let sent = match proof.visibility_body() {
        Some(body) => {
            writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 108,
                },
                body,
                true,
            )?;
            session.live_activity.display_published(body.to_vec());
            true
        }
        None => false,
    };
    let Some(visible) = confirm_visibility(session, services, state, proof) else {
        state.retire();
        return Ok(sent);
    };
    if visible.view.profile.kind != Kind::Pair {
        let _ = finish_visibility_only(session, services, state, visible);
        return Ok(true);
    }
    // Unchanged pair repeat does not send a panel or save again.
    if !visible.view.needs_visibility {
        return Ok(true);
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("forest auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("forest mail header cache"))?;
    if !pending.is_empty() {
        state.retire();
        return Ok(true);
    }
    let panel = if visible.view.before == Observed::ForestOnly {
        let Some(write) = prepare_first_write(session, services, state, &visible) else {
            state.retire();
            return Ok(true);
        };
        let Some(expected) = write.expectation() else {
            state.retire();
            return Ok(true);
        };
        if !cache_equal(expected.prior.document(), &shared)
            || !current(
                session,
                services,
                &visible.view.profile,
                &visible.view.who,
                false,
            )
        {
            state.retire();
            return Ok(true);
        }
        let saved = match services.store.commit_forest_first_display_current(write) {
            Ok(saved) => saved,
            Err(StoreError::CommitOutcomeUnknown) => {
                state.retire();
                return Err(super::db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => {
                state.retire();
                return Ok(true);
            }
        };
        // Known durable result is adopted even if a later current source
        // invariant fails. Never publish a positive or retry on mismatch.
        *shared = Some(saved.clone());
        verify_known_commit(
            session, services, state, &visible, &expected, &saved, &shared,
        )
    } else if visible.view.before == Observed::BrokenAfterPair {
        compare_reopened_pair(session, services, &visible, &shared)
    } else {
        None
    };
    let Some(panel) = panel else {
        state.retire();
        return Ok(true);
    };
    if !current(
        session,
        services,
        &visible.view.profile,
        &visible.view.who,
        false,
    ) {
        state.retire();
        return Ok(true);
    }
    send_panel(writer, panel.body())?;
    // Only actual successful wire publication can establish/complete the
    // observed pair phase. No other caller or packet can mint it.
    if current(
        session,
        services,
        &visible.view.profile,
        &visible.view.who,
        false,
    ) {
        state.phase = visible.view.after;
    } else {
        state.retire();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_visibility_reuses_original_wire_marker() {
        let closed = crate::journey_schedule::JourneySchedule::default();
        assert!(!closed.enabled && !closed.weekly_enabled && !closed.classic_enabled);
        let original = crate::live_activity_schedule::visibility_body(&closed).unwrap();
        let actual = encode_visibility(Kind::Closed).unwrap();
        assert_eq!(actual, original);
        let mut decoded = Vec::new();
        flate2::read::ZlibDecoder::new(actual.as_slice())
            .read_to_end(&mut decoded)
            .unwrap();
        assert_eq!(decoded, Kind::Closed.source_visibility());
        let mut marker = crate::live_activity_schedule::ActivitySession::default();
        marker.display_published(original);
        assert!(!marker.display_changed(&actual));
        assert!(marker.display_changed(&encode_visibility(Kind::PortalOnly).unwrap()));
        assert!(marker.display_changed(&encode_visibility(Kind::ForestOnly).unwrap()));
    }
}
