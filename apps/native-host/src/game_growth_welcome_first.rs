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
    if admission.kind() == ArchiveKind::Retained {
        if !admission.profile().is_closed()
            && current_owner(s, v, &admission).as_ref() == Some(&owner)
        {
            packets(writer, &growth_welcome_first::info_packets(false))?;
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
    drop(pending);
    drop(shared);
    Ok(())
}
