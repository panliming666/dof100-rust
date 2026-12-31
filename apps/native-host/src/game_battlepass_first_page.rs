use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    growth_equip_ticket::pass::{first_free_page::first_free_page, first_page_profile::Kind},
    live_activity_schedule::LiveActivityView,
    online_delivery::{OwnerBinding, PeerEndpoint, SharedWriter},
    store::{NativeAccountSnapshot, StoreError, battlepass_first_page_evidence::FirstPageEvidence},
};
use dof100_wire::MessageKey;
use flate2::{Compression, write::ZlibEncoder};
use serde_json::Value;
use std::{
    fs::File,
    io::{self, Read, Write},
    sync::Arc,
};
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Profile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
}
fn profile(s: &Services) -> Option<Profile> {
    let before = s.journey_schedule.refresh().ok()?;
    let file = File::open(s.activity_file.as_ref()?).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > 1_048_576 {
        return None;
    }
    let mut text = String::new();
    file.take(1_048_577).read_to_string(&mut text).ok()?;
    if text.len() > 1_048_576 {
        return None;
    }
    let raw = ActivitySnapshot::parse(&text).ok()?;
    let after = s.journey_schedule.refresh().ok()?;
    if Kind::from_exact_profile(&raw, &before, &after) != Some(Kind::FirstPage) {
        return None;
    }
    Some(Profile { raw, live: after })
}
fn visible() -> Option<Vec<u8>> {
    let ids = [414u16, 462, 482, 2449, 2520];
    let end = 2 + ids.len() * 15;
    let mut b = vec![0u8; end + 51];
    b[..2].copy_from_slice(&5u16.to_le_bytes());
    for (i, id) in ids.iter().enumerate() {
        b[2 + 15 * i..4 + 15 * i].copy_from_slice(&id.to_le_bytes());
        b[4 + 15 * i] = 1;
    }
    b[end] = 1;
    b[end + 1..end + 3].copy_from_slice(&2520u16.to_le_bytes());
    b[end + 3..end + 7].copy_from_slice(&i32::MAX.to_le_bytes());
    if !Kind::FirstPage.matches_decoded_visibility(&b) {
        return None;
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(&b).ok()?;
    z.finish().ok()
}
struct Fresh {
    peer: u32,
    endpoint: Arc<PeerEndpoint>,
    owner: String,
}
impl Fresh {
    fn matches(&self, s: &Session) -> bool {
        self.peer == s.peer
            && Arc::ptr_eq(&self.endpoint, &s.endpoint)
            && s.account.as_deref() == Some(self.owner.as_str())
            && s.verified_mac.is_some()
            && !s.channel_reconnect
            && !s.rejected
    }
}
struct Pending {
    role: u16,
    profile: Profile,
    fresh: Fresh,
}
#[derive(Default)]
pub(super) struct State {
    auth_seen: bool,
    fresh: Option<Fresh>,
    pending: Option<Pending>,
    published: Option<(OwnerBinding, Profile, i64)>,
}
impl State {
    pub(super) fn observe_authenticated(&mut self, s: &Session) {
        if self.auth_seen {
            return;
        }
        self.auth_seen = true;
        if s.selected.is_none()
            && s.verified_mac.is_some()
            && !s.channel_reconnect
            && !s.rejected
            && let Some(owner) = s.account.clone().filter(|o| !o.is_empty())
        {
            self.fresh = Some(Fresh {
                peer: s.peer,
                endpoint: s.endpoint.clone(),
                owner,
            });
        }
    }
    pub(super) fn retire(&mut self) {
        self.fresh = None;
        self.pending = None;
        self.published = None;
    }
    pub(super) fn capture_selection(&self, s: &Services, exact: bool) -> Option<Profile> {
        if !exact {
            return None;
        }
        self.fresh.as_ref()?;
        profile(s)
    }
    pub(super) fn completed_selection(&mut self, role: u16, p: Option<Profile>) {
        let fresh = self.fresh.take();
        self.retire();
        self.pending = fresh.zip(p).map(|(fresh, profile)| Pending {
            role,
            profile,
            fresh,
        });
    }
}
fn own_scope(s: &Session, services: &Services, selection: bool) -> Option<OwnerBinding> {
    let row = s.selected.as_ref()?;
    let snapshot = s.owner_snapshot.as_ref()?;
    let room = &s.room_runtime;
    if s.verified_mac.is_none()
        || (selection && s.town_login_ready_since.is_none())
        || (!selection && s.entry_quest_pending)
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
        || row.state().ok()?.get("grow_type").and_then(Value::as_u64) != Some(1)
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
    let who = super::sole_ordinary_hero_owner(s, services, Some(snapshot))?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&who)
        .is_some()
    {
        return None;
    }
    Some(who)
}
fn seconds(s: &Services) -> Option<i64> {
    i64::try_from(s.clock.unix_millis().ok()? / 1000)
        .ok()
        .filter(|v| *v > 0 && *v <= i64::MAX - 7200)
}
fn day(s: &Services) -> Option<i64> {
    Some((seconds(s)? + 7200) / 86400)
}
fn current(
    s: &Session,
    v: &Services,
    who: &OwnerBinding,
    p: &Profile,
    d: i64,
    selection: bool,
) -> bool {
    own_scope(s, v, selection).as_ref() == Some(who)
        && profile(v).as_ref() == Some(p)
        && day(v) == Some(d)
        && visible().is_some_and(|b| !s.live_activity.display_changed(&b))
}
pub(super) fn selection_visibility(
    s: &Session,
    v: &Services,
    p: Option<&Profile>,
    snapshot: &NativeAccountSnapshot,
) -> Option<Vec<u8>> {
    let p = p?;
    let [row] = snapshot.characters.as_slice() else {
        return None;
    };
    let selected = s.selected.as_ref()?;
    let marker = s
        .battlepass_first_page
        .fresh
        .as_ref()
        .is_some_and(|f| f.matches(s))
        || s.battlepass_first_page
            .pending
            .as_ref()
            .is_some_and(|f| f.role == row.id && f.profile == *p && f.fresh.matches(s));
    if !marker
        || row.id != selected.id
        || row.account_id != snapshot.account.id
        || (row != selected
            && crate::selection_switch::source_selected_runtime(snapshot, row)
                .ok()
                .as_ref()
                != Some(selected))
        || profile(v).as_ref() != Some(p)
    {
        return None;
    }
    let e = v
        .store
        .first_page_evidence(snapshot, &row.account_id, row.id)
        .ok()?;
    if v.store
        .first_page_evidence(snapshot, &row.account_id, row.id)
        .ok()
        .as_ref()
        != Some(&e)
        || profile(v).as_ref() != Some(p)
    {
        return None;
    }
    visible()
}
struct Current<'a> {
    s: &'a Session,
    v: &'a Services,
    who: &'a OwnerBinding,
    p: &'a Profile,
    d: i64,
    pending: &'a Pending,
}
impl Current<'_> {
    fn still_current(&self) -> bool {
        self.pending.role == self.who.character
            && self.pending.profile == *self.p
            && self.pending.fresh.matches(self.s)
            && current(self.s, self.v, self.who, self.p, self.d, true)
    }
}
pub(crate) struct FirstPageWrite<'a> {
    current: Current<'a>,
    evidence: FirstPageEvidence,
    cached: &'a NativeAccountSnapshot,
    seconds: i64,
    image: Value,
}
pub(crate) struct FirstPageWriteParts<'a> {
    current: Current<'a>,
    pub(crate) evidence: FirstPageEvidence,
    pub(crate) cached: &'a NativeAccountSnapshot,
    pub(crate) seconds: i64,
    pub(crate) image: Value,
}
impl FirstPageWriteParts<'_> {
    pub(crate) fn still_current(&self) -> bool {
        self.current.still_current()
    }
}
impl<'a> FirstPageWrite<'a> {
    pub(crate) fn into_parts(self) -> FirstPageWriteParts<'a> {
        FirstPageWriteParts {
            current: self.current,
            evidence: self.evidence,
            cached: self.cached,
            seconds: self.seconds,
            image: self.image,
        }
    }
}
pub(super) fn publish_selection(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    state: &mut State,
) -> io::Result<()> {
    let Some(pending) = state.pending.take() else {
        return Ok(());
    };
    let Some(who) = own_scope(s, v, true) else {
        return Ok(());
    };
    let Some(sec) = seconds(v) else {
        return Ok(());
    };
    let d = (sec + 7200) / 86400;
    let p = &pending.profile;
    if !pending.fresh.matches(s)
        || pending.role != who.character
        || !current(s, v, &who, p, d, true)
    {
        return Ok(());
    }
    let shared = v
        .auction
        .lock()
        .map_err(|_| io::Error::other("first page auction cache"))?;
    let pending_mail = v
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("first page pending mail"))?;
    if !pending_mail.is_empty() {
        return Ok(());
    }
    let Some(cached) = s.owner_snapshot.as_ref() else {
        return Ok(());
    };
    let Ok(e) = v
        .store
        .first_page_evidence(cached, &who.account, who.character)
    else {
        return Ok(());
    };
    if !e.matches_cache(shared.as_ref())
        || v.store
            .first_page_evidence(cached, &who.account, who.character)
            .ok()
            .as_ref()
            != Some(&e)
        || !current(s, v, &who, p, d, true)
    {
        return Ok(());
    }
    let Some(plan) = first_free_page(&who.account, who.character, sec, None).map_err(super::db)?
    else {
        return Ok(());
    };
    if plan.prior().is_some() {
        return Ok(());
    }
    let selected_before = s.selected.clone();
    let physical_before = cached.characters.clone();
    let rev_before = cached.revision;
    let opaque = FirstPageWrite {
        current: Current {
            s,
            v,
            who: &who,
            p,
            d,
            pending: &pending,
        },
        evidence: e.clone(),
        cached,
        seconds: sec,
        image: plan.image().clone(),
    };
    let next = match v.store.commit_first_page(opaque) {
        Ok(n) => n,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(());
        }
        Err(err) => return Err(super::db(err)),
    };
    let exact = next.account.id == who.account
        && next.revision == rev_before.saturating_add(1)
        && next.characters == physical_before
        && crate::selection_switch::source_selected_runtime(&next, &next.characters[0]).ok()
            == selected_before
        && next
            .globals
            .get("BattlePass")
            .and_then(Value::as_object)
            .is_some_and(|b| b.len() == 1 && b.get(&who.account) == Some(plan.image()));
    s.owner_snapshot = Some(next.clone());
    s.adopt_roster_snapshot(&next);
    super::cache_selected_resume_view(s, &next);
    if !exact
        || !e.postcommit_matches(&v.store, &next).unwrap_or(false)
        || !current(s, v, &who, p, d, true)
    {
        return Ok(());
    }
    for i in 0..3 {
        let f = plan.packet(i).map_err(super::db)?;
        writer.write_packet(
            MessageKey {
                class: f.class,
                opcode: f.opcode,
            },
            &f.body,
            f.compressed,
        )?;
    }
    s.battle_pass_view = Some(plan.marker().clone());
    for f in plan.isolated_source_hints().map_err(super::db)? {
        writer.write_packet(
            MessageKey {
                class: f.class,
                opcode: f.opcode,
            },
            &f.body,
            f.compressed,
        )?;
    }
    state.published = Some((who, p.clone(), d));
    drop(pending_mail);
    drop(shared);
    Ok(())
}
pub(super) fn already_published_ready(
    s: &Session,
    v: &Services,
    state: &mut State,
    exact: bool,
) -> bool {
    let valid = exact
        && state
            .published
            .as_ref()
            .is_some_and(|(who, p, d)| current(s, v, who, p, *d, false));
    if !valid {
        state.published = None;
    }
    valid
}

/// A013 borrows only the genuine current A012 publication. No new
/// admission, activity/profile, session or write authority is created.
pub(super) fn current_source_arad_page(s: &Session, v: &Services, revision: i64) -> bool {
    if !matches!(revision, 1 | 2) {
        return false;
    }
    let Some((who, p, d)) = s.battlepass_first_page.published.as_ref() else {
        crate::game::a013_source_diagnostic("page-publication-missing");
        return false;
    };
    if !current(s, v, who, p, *d, false) {
        crate::game::a013_source_diagnostic("page-current-observation-mismatch");
        return false;
    }
    let matched = s.battle_pass_view.as_ref().is_some_and(|m| {
        Some(m.character) == s.selected.as_ref().map(|r| r.id)
            && m.day == *d
            && m.revision == revision
    });
    if !matched {
        crate::game::a013_source_diagnostic("page-revision-marker-mismatch");
    }
    matched
}
