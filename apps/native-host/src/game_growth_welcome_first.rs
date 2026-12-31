//! Exact current own first source welcome after actual normal C4.
use super::{Services, Session, SharedWriter, db};
use crate::{
    growth_welcome_first::{
        self, ArchiveKind, FirstWelcome, OwnView,
        admission::{Admission, OwnRead},
    },
    online_delivery::OwnerBinding,
    store::{KnownWelcomeFirst, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use serde_json::Value;
use std::io;

fn now(v: &Services) -> Result<i64, StoreError> {
    i64::try_from(v.clock.unix_millis().map_err(|_| StoreError::Unavailable)? / 1000)
        .map_err(|_| StoreError::InvalidRecord)
}
fn current_owner(s: &Session, v: &Services, admission: &Admission) -> Option<OwnerBinding> {
    let selected = s.selected.as_ref()?;
    let snapshot = s.owner_snapshot.as_ref()?;
    let prior = &admission.prior().row;
    let room = &s.room_runtime;
    if s.verified_mac.is_none()
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || !room.backpack_init_sent
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.pending_story_walk.is_some()
        || room.settlement_started
        || room.settlement_published
        || room.channel_entry_area_pending
        || room.siroco_chain_quest != 0
        || room.wisdom.is_some()
        || room.active_dungeon_route.is_some()
        || s.arad_region != 0
        || snapshot.account.id != prior.account_id
        || snapshot.characters.as_slice() != std::slice::from_ref(prior)
        || selected.id != prior.id
        || selected.account_id != prior.account_id
    {
        return None;
    }
    if selected != prior
        && crate::selection_switch::source_selected_runtime(snapshot, prior)
            .ok()
            .as_ref()
            != Some(selected)
    {
        return None;
    }
    let owner = super::sole_ordinary_hero_owner(s, v, Some(snapshot))?;
    if v.town_presence.lock().ok()?.current_party(&owner).is_some() {
        return None;
    }
    let profile = super::growth_roster_designation_delivery::capture_profile(v)?;
    if &profile != admission.profile()
        || crate::journey::service_day(now(v).ok()?).ok()
            != Some(admission.prior().adventure_login_day)
    {
        return None;
    }
    Some(owner)
}
pub(crate) struct WelcomeCurrent<'a> {
    s: &'a Session,
    v: &'a Services,
    admission: &'a Admission,
    owner: &'a OwnerBinding,
}
impl WelcomeCurrent<'_> {
    pub(crate) fn prior(&self) -> &OwnRead {
        self.admission.prior()
    }
    pub(crate) fn still_current(&self) -> bool {
        current_owner(self.s, self.v, self.admission).as_ref() == Some(self.owner)
    }
    pub(crate) fn first_plan(&self) -> Result<FirstWelcome, StoreError> {
        if self.admission.kind() != ArchiveKind::Pending || !self.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let a = self.prior();
        let created = now(self.v)?;
        let expiry_base = now(self.v)?;
        growth_welcome_first::first_expected(
            &OwnView {
                row: &a.row,
                owner: &a.row.account_id,
                world_revision: a.world_revision,
                own_cera: a.own_cera,
                registration: &a.own_registration,
                document: &a.document,
                current_owner_verified: true,
            },
            self.admission.profile(),
            created,
            expiry_base,
        )?
        .ok_or(StoreError::RevisionConflict)
    }
}
pub(crate) struct SentInfo(KnownWelcomeFirst);
impl SentInfo {
    pub(crate) fn into_known(self) -> KnownWelcomeFirst {
        self.0
    }
}
fn adopt(
    s: &mut Session,
    owner: &OwnerBinding,
    previous: i64,
    next: i64,
    expected: &Value,
    registration: &Value,
) -> Result<(), StoreError> {
    let mut updated: NativeAccountSnapshot = s
        .owner_snapshot
        .clone()
        .ok_or(StoreError::RevisionConflict)?;
    if updated.revision != previous
        || next != previous.checked_add(1).ok_or(StoreError::InvalidRecord)?
        || updated.account.id != owner.account
        || updated
            .globals
            .get("BladeSong")
            .and_then(|v| v.get(&owner.account))
            != Some(expected)
    {
        return Err(StoreError::RevisionConflict);
    }
    updated.globals["BladeSong"][owner.account.as_str()] = registration.clone();
    updated.revision = next;
    s.owner_snapshot = Some(updated.clone());
    s.adopt_roster_snapshot(&updated);
    super::cache_selected_resume_view(s, &updated);
    Ok(())
}
fn packets(writer: &mut SharedWriter, frames: &[EntryPacket]) -> io::Result<()> {
    for p in frames {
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
pub(super) fn publish_actual(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    admission: Admission,
) -> io::Result<()> {
    let Some(owner) = current_owner(s, v, &admission) else {
        return Ok(());
    };
    let at = now(v).map_err(db)?;
    let Ok(read) = v
        .store
        .growth_welcome_current_read(&owner.account, owner.character, at)
    else {
        return Ok(());
    };
    if !admission
        .compare_after_c4(
            &owner.account,
            &read.row,
            true,
            admission.profile(),
            &read,
            at,
        )
        .map_err(db)?
        || v.store
            .growth_welcome_current_read(&owner.account, owner.character, at)
            .ok()
            .as_ref()
            != Some(&read)
        || current_owner(s, v, &admission).as_ref() != Some(&owner)
    {
        return Ok(());
    }
    let mut shared = v
        .auction
        .lock()
        .map_err(|_| io::Error::other("growth welcome cache"))?;
    let pending = v
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("growth welcome headers"))?;
    if !pending.is_empty() {
        return Ok(());
    }
    let expected_doc = crate::journey::NativeJourneyCatalog::pinned()
        .and_then(|catalog| catalog.document(read.document.document.as_ref()))
        .map_err(db)?;
    if !shared.as_ref().is_some_and(|d| {
        d.revision == read.document.revision && d.document.as_ref() == Some(&expected_doc)
    }) {
        return Ok(());
    }
    if matches!(
        admission.kind(),
        ArchiveKind::Retained | ArchiveKind::Rewarded(_)
    ) {
        if !admission.profile().is_closed()
            && current_owner(s, v, &admission).as_ref() == Some(&owner)
        {
            let mut info = growth_welcome_first::info_packets(false);
            for packet in &mut info {
                if packet.class == 0 && packet.opcode == 1589 && packet.body.len() == 43 {
                    packet.body[1] = admission.claimed_level_display();
                }
            }
            packets(writer, &info)?;
            if admission.natural_lv2_confirmed_projection() {
                // Real current retained C4 and its exact own publication
                // only. No new command, role selection, or route permission.
                s.growth_lv2_confirmation = Some(ConfirmationOrigin {
                    witness: ConfirmationWitness::ConfirmedSelection(ConfirmedSelectionOrigin {
                        admission,
                        owner,
                        ready: false,
                    }),
                });
            }
        }
        return Ok(());
    }
    if admission.profile().is_closed() {
        return Ok(());
    }
    let current = WelcomeCurrent {
        s,
        v,
        admission: &admission,
        owner: &owner,
    };
    let mail = match v.store.commit_welcome_mail(&current) {
        Ok(m) => m,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(());
        }
        Err(e) => return Err(db(e)),
    };
    *shared = Some(mail.document().clone());
    let first = match v.store.commit_welcome_first(&current, mail) {
        Ok(f) => f,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(());
        }
        Err(e) => return Err(db(e)),
    };
    adopt(
        s,
        &owner,
        read.world_revision,
        first.revision(),
        &read.own_registration,
        first.registration(),
    )
    .map_err(db)?;
    let current = WelcomeCurrent {
        s,
        v,
        admission: &admission,
        owner: &owner,
    };
    if !v
        .store
        .verify_welcome_first(&current, &first)
        .unwrap_or(false)
        || !current.still_current()
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 99,
        },
        &[1, 0],
        false,
    )?;
    let mut feedback = Vec::new();
    crate::ordinary3_entry::feedback(
        &mut feedback,
        "成长加速 · 指定角色 · 成长加速角色专享礼盒 ×1 已寄到当前角色邮箱，请查收附件。",
    )
    .map_err(db)?;
    packets(writer, &feedback)?;
    packets(writer, &growth_welcome_first::info_packets(true))?;
    let before = first.registration().clone();
    let revision = first.revision();
    let info = match v.store.commit_welcome_info(&current, SentInfo(first)) {
        Ok(i) => i,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(());
        }
        Err(e) => return Err(db(e)),
    };
    adopt(
        s,
        &owner,
        revision,
        info.revision(),
        &before,
        info.registration(),
    )
    .map_err(db)?;
    if read.row.level == 2
        && !admission.profile().is_closed()
        && current_owner(s, v, &admission).as_ref() == Some(&owner)
    {
        s.growth_lv2_confirmation = Some(ConfirmationOrigin {
            witness: ConfirmationWitness::Pending(PendingConfirmationOrigin {
                admission,
                owner,
                revision: info.revision(),
                registration: info.registration().clone(),
                ready: false,
            }),
        });
    }
    drop(pending);
    drop(shared);
    Ok(())
}

/// Private selected-activity observation, never created from client fields
/// or a raw persisted row. The existing C1-C7 lifecycle retires it.
pub(crate) struct ConfirmationOrigin {
    witness: ConfirmationWitness,
}
enum ConfirmationWitness {
    Pending(PendingConfirmationOrigin),
    ConfirmedSelection(ConfirmedSelectionOrigin),
}
struct PendingConfirmationOrigin {
    admission: Admission,
    owner: OwnerBinding,
    revision: i64,
    registration: Value,
    ready: bool,
}
impl PendingConfirmationOrigin {
    fn current(&self, s: &Session, v: &Services) -> bool {
        current_owner(s, v, &self.admission).as_ref() == Some(&self.owner)
            && !self.admission.profile().is_closed()
            && self.admission.prior().row.level == 2
            && self.registration["Revision"] == 3
            && self.registration["AccelerationConfirmed"] == false
            && s.owner_snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.revision == self.revision
                    && snapshot
                        .globals
                        .get("BladeSong")
                        .and_then(|v| v.get(&self.owner.account))
                        == Some(&self.registration)
            })
    }
}
struct ConfirmedSelectionOrigin {
    admission: Admission,
    owner: OwnerBinding,
    ready: bool,
}
impl ConfirmedSelectionOrigin {
    fn current(&self, s: &Session, v: &Services) -> bool {
        self.admission.kind() == ArchiveKind::Retained
            && self.admission.natural_lv2_confirmed_projection()
            && !s.entry_quest_pending
            && current_owner(s, v, &self.admission).as_ref() == Some(&self.owner)
            && s.owner_snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.revision == self.admission.prior().world_revision
                    && snapshot
                        .globals
                        .get("BladeSong")
                        .and_then(|book| book.get(&self.owner.account))
                        == Some(&self.admission.prior().own_registration)
            })
    }
}
pub(super) fn observe_confirmation_ready(s: &mut Session, v: &Services) {
    let Some(mut mark) = s.growth_lv2_confirmation.take() else {
        return;
    };
    let valid = match &mut mark.witness {
        ConfirmationWitness::Pending(origin) => {
            let valid = origin.current(s, v);
            origin.ready = valid;
            valid
        }
        ConfirmationWitness::ConfirmedSelection(origin) => {
            let valid = origin.current(s, v);
            origin.ready = valid;
            valid
        }
    };
    if valid {
        s.growth_lv2_confirmation = Some(mark);
    }
}

/// Read-only provenance from the existing, actual selected/ready owner. This
/// is not an entry token, authorization, transaction or caller-supplied data.
pub(crate) struct NaturalLv2ConfirmedCurrent<'a> {
    session: &'a Session,
    services: &'a Services,
    origin: &'a ConfirmedSelectionOrigin,
    prior: OwnRead,
    snapshot: &'a NativeAccountSnapshot,
    seconds: i64,
}
impl NaturalLv2ConfirmedCurrent<'_> {
    pub(crate) fn prior(&self) -> &OwnRead {
        &self.prior
    }
    /// Borrow the existing bound snapshot; no additional account transport.
    pub(crate) fn snapshot(&self) -> &NativeAccountSnapshot {
        self.snapshot
    }
    pub(crate) fn seconds(&self) -> i64 {
        self.seconds
    }
    /// In-memory current check only; the separate bounded business store
    /// caller must independently verify the indexed physical prior under locks.
    pub(crate) fn still_current(&self) -> bool {
        self.origin.ready
            && self.origin.current(self.session, self.services)
            && self
                .session
                .owner_snapshot
                .as_ref()
                .is_some_and(|snapshot| std::ptr::eq(snapshot, self.snapshot))
            && self.origin.admission.prior() == &self.prior
    }
}
/// Must be obtained before taking the business locks, with the existing
/// current selected owner. Independently read the whole indexed archive twice.
pub(in crate::game) fn current_natural_lv2_confirmed_scope<'a>(
    s: &'a Session,
    v: &'a Services,
) -> Option<NaturalLv2ConfirmedCurrent<'a>> {
    let mark = s.growth_lv2_confirmation.as_ref()?;
    let ConfirmationWitness::ConfirmedSelection(origin) = &mark.witness else {
        return None;
    };
    if !origin.ready || !origin.current(s, v) {
        return None;
    }
    let at = now(v).ok()?;
    let prior = v
        .store
        .growth_welcome_current_read(&origin.owner.account, origin.owner.character, at)
        .ok()?;
    if &prior != origin.admission.prior()
        || v.store
            .growth_welcome_current_read(&origin.owner.account, origin.owner.character, at)
            .ok()
            .as_ref()
            != Some(&prior)
    {
        return None;
    }
    let snapshot = s.owner_snapshot.as_ref()?;
    origin
        .admission
        .validate_snapshot(snapshot, &prior.row, at)
        .ok()?;
    let normalized = crate::journey::NativeJourneyCatalog::pinned()
        .ok()?
        .document(prior.document.document.as_ref())
        .ok()?;
    let shared = v.auction.lock().ok()?;
    let pending = v.pending_mail_headers.lock().ok()?;
    if !pending.is_empty()
        || !shared.as_ref().is_some_and(|doc| {
            doc.revision == prior.document.revision && doc.document.as_ref() == Some(&normalized)
        })
    {
        return None;
    }
    let scope = NaturalLv2ConfirmedCurrent {
        session: s,
        services: v,
        origin,
        prior,
        snapshot,
        seconds: at,
    };
    scope.still_current().then_some(scope)
}
pub(crate) struct ConfirmationCurrent<'a> {
    session: &'a Session,
    services: &'a Services,
    origin: &'a PendingConfirmationOrigin,
    prior: &'a OwnRead,
}
impl ConfirmationCurrent<'_> {
    pub(crate) fn prior(&self) -> &OwnRead {
        self.prior
    }
    pub(crate) fn still_current(&self) -> bool {
        self.origin.ready
            && self.origin.current(self.session, self.services)
            && self.prior.row == self.origin.admission.prior().row
            && self.prior.world_revision == self.origin.revision
            && self.prior.own_registration == self.origin.registration
    }
}

pub(super) fn try_confirm_natural_lv2(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    body: &[u8],
) -> io::Result<bool> {
    if body != [1] {
        return Ok(false);
    }
    let Some(mark) = s.growth_lv2_confirmation.take() else {
        return Ok(false);
    };
    let origin = match mark.witness {
        ConfirmationWitness::Pending(origin) => origin,
        witness @ ConfirmationWitness::ConfirmedSelection(_) => {
            s.growth_lv2_confirmation = Some(ConfirmationOrigin { witness });
            return Ok(false);
        }
    };
    if !origin.ready || !origin.current(s, v) {
        return Ok(false);
    }
    let at = now(v).map_err(db)?;
    let Ok(prior) =
        v.store
            .growth_welcome_current_read(&origin.owner.account, origin.owner.character, at)
    else {
        return Ok(false);
    };
    if prior.world_revision != origin.revision
        || prior.own_registration != origin.registration
        || prior.row != origin.admission.prior().row
        || prior.row.level != 2
    {
        return Ok(false);
    }
    let expected_doc = crate::journey::NativeJourneyCatalog::pinned()
        .and_then(|catalog| catalog.document(prior.document.document.as_ref()))
        .map_err(db)?;
    let shared = v
        .auction
        .lock()
        .map_err(|_| io::Error::other("growth confirmation cache"))?;
    let pending = v
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("growth confirmation headers"))?;
    if !pending.is_empty()
        || !shared.as_ref().is_some_and(|doc| {
            doc.revision == prior.document.revision && doc.document.as_ref() == Some(&expected_doc)
        })
    {
        return Ok(false);
    }
    let Some(row) = s.selected.clone() else {
        return Ok(false);
    };
    // Existing source-shaped owner actor getters, from the actual selected
    // owner. No synthetic actor or capture replay.
    let mut summary = super::initial_town_ready_actor(s, v, &row, false).map_err(db)?;
    let detail = super::initial_town_ready_actor(s, v, &row, true).map_err(db)?;
    if summary.len() < 151 || detail.len() < 36 || summary[0] != 0 || summary[95..99] != [0; 4] {
        return Ok(false);
    }
    let mut feedback = Vec::new();
    crate::mailbox_commands::activity(
        &mut feedback,
        "成长加速 · 已转换。请重新打开当前等级的地下城选图，若提示转职请先完成转职。",
        false,
    )
    .map_err(db)?;
    let current = ConfirmationCurrent {
        session: s,
        services: v,
        origin: &origin,
        prior: &prior,
    };
    let known = match v.store.commit_natural_lv2_confirmation(&current) {
        Ok(known) => known,
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            return Ok(false);
        }
        Err(error) => return Err(db(error)),
    };
    adopt(
        s,
        &origin.owner,
        prior.world_revision,
        known.revision(),
        &prior.own_registration,
        known.registration(),
    )
    .map_err(db)?;
    let fresh = v
        .store
        .growth_welcome_current_read(
            &origin.owner.account,
            origin.owner.character,
            now(v).map_err(db)?,
        )
        .map_err(db)?;
    if !known.matches_retained(&prior, &fresh)
        || current_owner(s, v, &origin.admission).as_ref() != Some(&origin.owner)
    {
        return Ok(true);
    }
    let mut prompt = vec![0; 14];
    prompt[1] = 1;
    for offset in [2, 6, 10] {
        prompt[offset..offset + 4].copy_from_slice(&1i32.to_le_bytes());
    }
    // Fixed original UserInfo637For mode0 client-facing limit. This is
    // presentation only, not authorization or server dungeon entry.
    summary[95..99].copy_from_slice(&100i32.to_le_bytes());
    writer.write_packet(
        MessageKey {
            class: 1,
            opcode: 1593,
        },
        &[1],
        false,
    )?;
    packets(
        writer,
        &[
            EntryPacket {
                class: 0,
                opcode: 1605,
                body: prompt,
                compressed: false,
            },
            EntryPacket {
                class: 0,
                opcode: 2,
                body: summary,
                compressed: false,
            },
            EntryPacket {
                class: 0,
                opcode: 2,
                body: detail,
                compressed: false,
            },
            EntryPacket {
                class: 0,
                opcode: 1606,
                body: vec![0; 12],
                compressed: false,
            },
        ],
    )?;
    packets(writer, &feedback)?;
    Ok(true)
}
