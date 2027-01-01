//! A030 current-source first-welcome typed comparison, original #706
//! and original A032 prior-zero #714. No network, storage, packet writer,
//! session authority, ordinary C4 gate replacement or state change.
//! A future caller must independently obtain actual current auth/roster
//! lifecycle and indexed physical proof. In particular first pending needs
//! the opaque actual existing A032 known commit, not a fabricated record.
//! Retained archive is read-only and may not repair or award anything.
use super::{ArchiveKind, OwnView, classify};
use crate::{
    growth_roster_designation::Observation,
    journey::service_day,
    store::{CharacterRecord, JourneyDocument, KnownRosterDesignation, RosterRead, StoreError},
};
use serde_json::Value;

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Future dedicated indexed own snapshot only. It must return no raw
/// account credential/hash or unrelated world state. The whole owned
/// source registration/document must be prefiltered and bounded before
/// transport. This comparison type never supplies store authority.
#[derive(Clone, PartialEq)]
pub(crate) struct OwnRead {
    pub(crate) row: CharacterRecord,
    pub(crate) world_revision: i64,
    pub(crate) world_digest: String,
    pub(crate) role_digest: String,
    pub(crate) account_ordinal: i32,
    pub(crate) own_cera: i64,
    pub(crate) own_registration: Value,
    pub(crate) adventure_login_day: i32,
    pub(crate) adventure_login_days: i64,
    pub(crate) document: JourneyDocument,
    pub(crate) document_digest: Option<String>,
    // Pending only: exact same in-transaction existing own RosterRead,
    // including private world/row/document digests. Never synthesize it.
    pub(crate) pending_roster_read: Option<RosterRead>,
}
impl std::fmt::Debug for OwnRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WelcomeOwnRead(redacted)")
    }
}
impl OwnRead {
    fn shape(&self, now: i64) -> Result<bool, StoreError> {
        if now <= 0
            || self.account_ordinal < 0
            || self.world_revision <= 0
            || !digest(&self.world_digest)
            || !digest(&self.role_digest)
            || self.own_cera != 0
            || self.adventure_login_day != service_day(now)?
            || self.adventure_login_days != 1
        {
            return Ok(false);
        }
        Ok(
            match (
                self.document.revision,
                &self.document.document,
                &self.document_digest,
            ) {
                (0, None, None) => true,
                (rev, Some(_), Some(hash)) => rev > 0 && digest(hash),
                _ => false,
            },
        )
    }
    pub(crate) fn observed_reward_archive(&self, now: i64) -> Result<bool, StoreError> {
        Ok(matches!(self.archive(now)?, Some(ArchiveKind::Rewarded(_))))
    }
    fn archive(&self, now: i64) -> Result<Option<ArchiveKind>, StoreError> {
        if !self.shape(now)? {
            return Ok(None);
        }
        classify(
            &OwnView {
                row: &self.row,
                owner: &self.row.account_id,
                world_revision: self.world_revision,
                own_cera: self.own_cera,
                registration: &self.own_registration,
                document: &self.document,
                // This flag is comparison-only here. The future actual
                // game/store caller must prove the concrete current owner.
                current_owner_verified: true,
            },
            now,
        )
    }
}

/// Source exact expected comparisons only: dedicated sibling store proves
/// actual SQL whole equality and digest before constructing an OwnRead.
pub(crate) fn expected_registration(
    owner: &str,
    role: u16,
    level: u8,
    registered: i64,
    revision: i64,
) -> Option<Value> {
    if !matches!(level, 1 | 2) {
        return None;
    }
    match revision {
        1 => Some(super::canonical_pending(owner, role, level, registered)),
        3 => Some(super::canonical_sent(owner, role, level, registered, false)),
        4 if level == 2 => Some(super::canonical_confirmed_lv2(owner, role, registered)),
        _ => None,
    }
}
/// Exact source registration comparison for an already independently observed row.
/// Reward revisions retain their Lv2 registration after continued campaign play.
pub(crate) fn expected_registration_for_row(
    row: &CharacterRecord,
    registered: i64,
    revision: i64,
) -> Option<Value> {
    if let Some(tier) = super::level20_archive::Tier::from_observed_role(row, revision) {
        return Some(tier.expected_member(row, registered));
    }
    expected_registration(
        &row.account_id,
        row.id,
        super::registration_level(row, revision),
        registered,
        revision,
    )
}

pub(crate) fn expected_retained_document(
    owner: &str,
    role: u16,
    created: i64,
    expires: i64,
) -> Value {
    super::expected_document(owner, role, created, expires)
}

/// Pure input distinction, not an authenticated role or route. Pending
/// first must have the opaque actual A032 known receipt and the separate
/// actually published first response. Retained is only a checked archive
/// and must be tied to actual fresh roster/return lifecycle by the caller.
pub(crate) enum SelectionOrigin<'a> {
    KnownFirstDesignation {
        known: &'a KnownRosterDesignation,
        actual_first_response_published: bool,
    },
    ActualFreshClosedRoster,
    ProgressedRoster,
    ActualOwnedRetainedReturn,
}

/// Captured exact comparison data from the actual current preselection
/// and complete independently indexed prior. It cannot send or write.
pub(crate) struct Admission {
    prior: OwnRead,
    day: i32,
    current_profile: Observation,
    kind: ArchiveKind,
}
impl std::fmt::Debug for Admission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WelcomeAdmission(redacted)")
    }
}
impl Admission {
    /// Future actual game bridge must use the real current singleton
    /// roster and actual C1/C8 or actual own C7 return, before existing
    /// normal C4 marker retirement. The pure comparison is not a bypass.
    pub(crate) fn compare_before_c4(
        request: &[u8],
        current_account: &str,
        actual_roster: &[CharacterRecord],
        actual_no_selected_role: bool,
        observed: (SelectionOrigin<'_>, &Observation),
        read: &OwnRead,
        now: i64,
    ) -> Result<Option<Self>, StoreError> {
        let (origin, profile) = observed;
        if request != [0, 0]
            || !actual_no_selected_role
            || current_account.is_empty()
            || current_account != read.row.account_id
            || actual_roster != std::slice::from_ref(&read.row)
        {
            return Ok(None);
        }
        let Some(kind) = read.archive(now)? else {
            return Ok(None);
        };
        let proven = match (kind, origin) {
            (
                ArchiveKind::Pending,
                SelectionOrigin::KnownFirstDesignation {
                    known,
                    actual_first_response_published: true,
                },
            ) if !profile.is_closed() && known.current() => {
                let saved = &known.saved().view;
                read.pending_roster_read.as_ref() == Some(known.saved())
                    && saved.revision == read.world_revision
                    && saved.account == current_account
                    && saved.row == read.row
                    && saved.own_cera == Some(0)
                    && saved.own_registration.as_ref() == Some(&read.own_registration)
            }
            (ArchiveKind::Retained, SelectionOrigin::ProgressedRoster) => {
                super::progressed(&read.row)
            }
            (
                ArchiveKind::Rewarded(_),
                SelectionOrigin::ProgressedRoster | SelectionOrigin::ActualOwnedRetainedReturn,
            ) => super::progressed(&read.row) && !profile.is_closed(),
            (
                ArchiveKind::Retained,
                SelectionOrigin::ActualFreshClosedRoster
                | SelectionOrigin::ActualOwnedRetainedReturn,
            ) => true,
            _ => false,
        };
        if !proven {
            return Ok(None);
        }
        Ok(Some(Self {
            prior: read.clone(),
            day: service_day(now)?,
            current_profile: profile.clone(),
            kind,
        }))
    }

    /// After actual successful ordinary C4 and current selected peer
    /// ownership, the future bridge must repeat indexed read and compare
    /// exact same owner/physical/world/doc/profile/day. Never adopt or
    /// publish from the previous roster proof alone.
    pub(crate) fn compare_after_c4(
        &self,
        current_account: &str,
        selected: &CharacterRecord,
        actual_current_selected_owner: bool,
        profile: &Observation,
        fresh: &OwnRead,
        now: i64,
    ) -> Result<bool, StoreError> {
        if now <= 0
            || !actual_current_selected_owner
            || current_account != self.prior.row.account_id
            || selected != &self.prior.row
            || profile != &self.current_profile
            || &self.prior != fresh
            || service_day(now)? != self.day
        {
            return Ok(false);
        }
        Ok(fresh.archive(now)? == Some(self.kind))
    }

    pub(crate) fn validate_snapshot(
        &self,
        snapshot: &crate::store::NativeAccountSnapshot,
        row: &CharacterRecord,
        now: i64,
    ) -> Result<(), StoreError> {
        crate::town_entry::growth_welcome_packet_account(snapshot, row)?;
        if service_day(now)? != self.day
            || snapshot.revision != self.prior.world_revision
            || snapshot.account.id != self.prior.row.account_id
            || row != &self.prior.row
            || snapshot.characters.as_slice() != std::slice::from_ref(row)
            || snapshot
                .globals
                .get("BladeSong")
                .and_then(|v| v.get(&row.account_id))
                != Some(&self.prior.own_registration)
        {
            return Err(StoreError::RevisionConflict);
        }
        Ok(())
    }
    /// Read-only projection of the original registration after settlement.
    /// Does not grant a server-side dungeon route or alter authentication.
    pub(crate) fn registered_growth_prompt(&self) -> Option<Vec<u8>> {
        if (self.prior.row.level != 2 && !super::progressed(&self.prior.row))
            || self.current_profile.is_closed()
        {
            return None;
        }
        let active = self.prior.own_registration["AccelerationConfirmed"].as_bool()?;
        let mut body = vec![0; 14];
        body[1] = 1;
        let count = i32::from(active).to_le_bytes();
        body[2..6].copy_from_slice(&count);
        body[6..10].copy_from_slice(&1i32.to_le_bytes());
        body[10..14].copy_from_slice(&count);
        Some(body)
    }
    pub(crate) fn confirmed_display(&self) -> bool {
        (self.prior.row.level == 2 || super::progressed(&self.prior.row))
            && !self.current_profile.is_closed()
            && (self.prior.own_registration["Revision"] == 4
                || matches!(self.kind, ArchiveKind::Rewarded(_)))
            && self.prior.own_registration["AccelerationConfirmed"] == Value::Bool(true)
    }
    pub(crate) fn claimed_level_display(&self) -> u8 {
        match self.kind {
            ArchiveKind::Rewarded(tier) => tier.level(),
            ArchiveKind::Retained | ArchiveKind::Pending => 0,
        }
    }
    pub(crate) fn natural_lv2_confirmed_projection(&self) -> bool {
        self.prior.row.level == 2 && self.confirmed_display()
    }
    pub(crate) fn profile(&self) -> &Observation {
        &self.current_profile
    }
    pub(crate) fn kind(&self) -> ArchiveKind {
        self.kind
    }

    /// Only immutable compare data. Not a payload for any general writer.
    pub(crate) fn prior(&self) -> &OwnRead {
        &self.prior
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, live_activity_schedule::LiveActivityView};
    use serde_json::json;
    const NOW: i64 = 1_800_000_000;
    const DIGEST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    fn fixture(retained: bool) -> OwnRead {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"cera":0}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let registration = if retained {
            super::super::canonical_sent(&row.account_id, row.id, row.level, NOW - 10, false)
        } else {
            super::super::canonical_pending(&row.account_id, row.id, row.level, NOW - 10)
        };
        let document = if retained {
            JourneyDocument {
                revision: 1,
                document: Some(super::super::expected_document(
                    &row.account_id,
                    row.id,
                    NOW - 5,
                    NOW - 5 + 30 * 86400,
                )),
            }
        } else {
            JourneyDocument {
                revision: 0,
                document: None,
            }
        };
        OwnRead {
            row,
            world_revision: 9,
            world_digest: DIGEST.into(),
            role_digest: DIGEST.into(),
            account_ordinal: 0,
            own_cera: 0,
            own_registration: registration,
            adventure_login_day: service_day(NOW).unwrap(),
            adventure_login_days: 1,
            document,
            document_digest: retained.then(|| DIGEST.into()),
            pending_roster_read: None,
        }
    }
    fn observation(active: bool) -> Observation {
        let raw = json!({"Revision":1,"MasterEnabled":active,"Events":[
            {"Id":2107,"Name":"成长加速作战","Enabled":active},
            {"Id":2403,"Name":"其他","Enabled":false}
        ]})
        .to_string();
        let live = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&raw).unwrap(),
            generation: 1,
            rejected: false,
        };
        Observation::checked(&raw, &live).unwrap()
    }
    #[test]
    fn retained_exact_same_owner_profile_day_only_and_no_pending_from_read() {
        let read = fixture(true);
        let closed = observation(false);
        let active = observation(true);
        for profile in [&closed, &active] {
            let compare = Admission::compare_before_c4(
                &[0, 0],
                &read.row.account_id,
                std::slice::from_ref(&read.row),
                true,
                (SelectionOrigin::ActualFreshClosedRoster, profile),
                &read,
                NOW,
            )
            .unwrap()
            .unwrap();
            assert_eq!(compare.kind(), ArchiveKind::Retained);
            assert!(compare.prior() == &read);
            assert!(
                compare
                    .compare_after_c4(&read.row.account_id, &read.row, true, profile, &read, NOW)
                    .unwrap()
            );
            let mut changed = read.clone();
            changed.world_digest =
                "2222222222222222222222222222222222222222222222222222222222222222".into();
            assert!(
                !compare
                    .compare_after_c4(
                        &read.row.account_id,
                        &read.row,
                        true,
                        profile,
                        &changed,
                        NOW
                    )
                    .unwrap()
            );
            assert!(
                !compare
                    .compare_after_c4("fixture_other", &read.row, true, profile, &read, NOW)
                    .unwrap()
            );
            assert!(
                !compare
                    .compare_after_c4(&read.row.account_id, &read.row, false, profile, &read, NOW)
                    .unwrap()
            );
            assert!(
                !compare
                    .compare_after_c4(
                        &read.row.account_id,
                        &read.row,
                        true,
                        profile,
                        &read,
                        NOW + 86400
                    )
                    .unwrap()
            );
        }
        let pending = fixture(false);
        assert!(
            Admission::compare_before_c4(
                &[0, 0],
                &pending.row.account_id,
                std::slice::from_ref(&pending.row),
                true,
                (SelectionOrigin::ActualFreshClosedRoster, &active),
                &pending,
                NOW
            )
            .unwrap()
            .is_none()
        );
        assert!(
            Admission::compare_before_c4(
                &[0, 0],
                &pending.row.account_id,
                std::slice::from_ref(&pending.row),
                true,
                (SelectionOrigin::ActualOwnedRetainedReturn, &active),
                &pending,
                NOW
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn campaign_reselect_keeps_registration_without_replaying_rewards() {
        use super::super::level20_archive::Tier;
        use dof100_domain::native_level_progression::experience_for_level;
        let enabled = crate::campaign86::configured().unwrap().is_some();
        let active = observation(true);
        let stamps = [
            (NOW - 50, NOW - 50 + 30 * 86400),
            (NOW - 40, NOW - 40 + 30 * 86400),
            (NOW - 30, NOW - 30 + 30 * 86400),
        ];
        for tier in [Tier::First10, Tier::Second20] {
            let mut read = fixture(true);
            read.row.level = 20;
            read.own_registration = tier.expected_member(&read.row, NOW - 60);
            read.document = JourneyDocument {
                revision: i64::try_from(tier.count()).unwrap(),
                document: tier
                    .expected_archive(&read.row, NOW - 60, &stamps[..tier.count()], NOW)
                    .unwrap(),
            };
            let admit = |read: &OwnRead| {
                Admission::compare_before_c4(
                    &[0, 0],
                    &read.row.account_id,
                    std::slice::from_ref(&read.row),
                    true,
                    (SelectionOrigin::ProgressedRoster, &active),
                    read,
                    NOW,
                )
                .unwrap()
            };
            for (level, awakened) in [
                (20, false),
                (21, false),
                (50, true),
                (86, true),
                (86, false),
            ] {
                read.row.level = level;
                let mut state = json!({"job":2,"level":level,"exp":experience_for_level(level).unwrap(),
                    "fatigue":143,"grow_type":1,"tutorial_finished":true,"cera":0,
                    "accepted_quests":[3145],"completed_quests":[]});
                if awakened {
                    state["accepted_quests"] = json!([]);
                    state["completed_quests"] = json!([3356, 3378]);
                    read.row.state_json = state.to_string();
                    read.row =
                        crate::premium_reconcile::grant_awakening_stage(&read.row, 0x11).unwrap();
                    state = read.row.state().unwrap();
                    assert_eq!(state["grow_type"], 0x11);
                    for (field, value) in [
                        ("completed_quests", json!([3356])),
                        ("completed_quests", json!([3378])),
                        ("completed_quests", json!([3356, 3357])),
                        ("completed_quests", json!([3356, 3357, 3378])),
                        ("grow_type", json!(0x12)),
                        ("grow_type", json!(0x21)),
                    ] {
                        let mut invalid = state.clone();
                        invalid[field] = value;
                        read.row.state_json = invalid.to_string();
                        assert!(admit(&read).is_none());
                    }
                }
                read.row.state_json = state.to_string();
                crate::town_entry::validate_ordinary_entry_character(&read.row).unwrap();
                let admission = admit(&read);
                assert_eq!(admission.is_some(), enabled);
                if let Some(a) = admission {
                    assert_eq!(a.kind(), ArchiveKind::Rewarded(tier));
                    assert_eq!(a.claimed_level_display(), tier.level());
                    let owner = &read.row.account_id;
                    let mut snapshot = crate::store::NativeAccountSnapshot {
                        account: crate::store::AccountRecord {
                            id: owner.clone(),
                            created: NOW - 70,
                            password_hash: None,
                            other: Default::default(),
                        },
                        revision: read.world_revision,
                        globals: json!({
                            "BladeSong":{(owner):read.own_registration},
                            "AccountCera":{(owner):0},
                            "AdventureAccounts":{(owner):{"LoginDay":read.adventure_login_day,"LoginDays":1}}
                        }),
                        characters: vec![read.row.clone()],
                    };
                    a.validate_snapshot(&snapshot, &read.row, NOW).unwrap();
                    snapshot.globals["BladeSong"][owner]["InitialLevel"] = json!(level);
                    assert!(a.validate_snapshot(&snapshot, &read.row, NOW).is_err());
                    assert!(
                        a.compare_after_c4(
                            &read.row.account_id,
                            &read.row,
                            true,
                            &active,
                            &read,
                            NOW
                        )
                        .unwrap()
                    );
                    assert!(
                        !a.compare_after_c4(
                            &read.row.account_id,
                            &read.row,
                            false,
                            &active,
                            &read,
                            NOW
                        )
                        .unwrap()
                    );
                    let mut stale = read.clone();
                    stale.world_revision += 1;
                    assert!(
                        !a.compare_after_c4(
                            &read.row.account_id,
                            &read.row,
                            true,
                            &active,
                            &stale,
                            NOW
                        )
                        .unwrap()
                    );
                }
                for (field, value) in [
                    ("exp", json!(1)),
                    ("fatigue", json!(157)),
                    ("completed_quests", json!([3145])),
                    ("accepted_quests", json!([u32::MAX])),
                    ("completed_quests", json!([null])),
                ] {
                    let mut bad = state.clone();
                    bad[field] = value;
                    read.row.state_json = bad.to_string();
                    assert!(admit(&read).is_none());
                }
            }
        }
    }
    #[test]
    fn detached_source_postreward_display_and_archive_read_only_boundaries() {
        use super::super::level20_archive::Tier;
        let active = observation(true);
        let closed = observation(false);
        for (tier, revision, claimed) in [(Tier::First10, 5, 10), (Tier::Second20, 6, 20)] {
            // Detached pure source-shape observation: not a real role or receipt.
            let mut read = fixture(true);
            read.row.level = 20;
            read.row.state_json = json!({"level":20,"exp":1219958,"fatigue":144,"grow_type":1,
                "tutorial_finished":true,"cera":0,"accepted_quests":[],"completed_quests":[]})
            .to_string();
            let registered = NOW - 60;
            let stamps = [
                (NOW - 50, NOW - 50 + 30 * 86400),
                (NOW - 40, NOW - 40 + 30 * 86400),
                (NOW - 30, NOW - 30 + 30 * 86400),
            ];
            read.own_registration = tier.expected_member(&read.row, registered);
            assert_eq!(read.own_registration["Revision"], revision);
            read.document = JourneyDocument {
                revision: i64::try_from(tier.count()).unwrap(),
                document: tier
                    .expected_archive(&read.row, registered, &stamps[..tier.count()], NOW)
                    .unwrap(),
            };
            let prior = read.clone();
            let observed = Admission::compare_before_c4(
                &[0, 0],
                &read.row.account_id,
                std::slice::from_ref(&read.row),
                true,
                (SelectionOrigin::ProgressedRoster, &active),
                &read,
                NOW,
            )
            .unwrap()
            .unwrap();
            assert_eq!(observed.kind(), ArchiveKind::Rewarded(tier));
            assert_eq!(observed.claimed_level_display(), claimed);
            assert!(observed.confirmed_display());
            assert!(!observed.natural_lv2_confirmed_projection());
            let mut expected = [0u8; 14];
            expected[1] = 1;
            for offset in [2, 6, 10] {
                expected[offset..offset + 4].copy_from_slice(&1i32.to_le_bytes());
            }
            assert_eq!(observed.registered_growth_prompt().unwrap(), expected);
            assert!(read == prior);
            assert!(
                Admission::compare_before_c4(
                    &[0, 0],
                    &read.row.account_id,
                    std::slice::from_ref(&read.row),
                    true,
                    (SelectionOrigin::ProgressedRoster, &closed),
                    &read,
                    NOW,
                )
                .unwrap()
                .is_none()
            );
            assert!(
                Admission::compare_before_c4(
                    &[0, 0],
                    &read.row.account_id,
                    std::slice::from_ref(&read.row),
                    true,
                    (SelectionOrigin::ActualFreshClosedRoster, &active),
                    &read,
                    NOW,
                )
                .unwrap()
                .is_none()
            );
            let mut missing = read.clone();
            missing.document.document.as_mut().unwrap()["BladeSongDeliveries"]
                .as_object_mut()
                .unwrap()
                .remove(&format!("{}/level/10", missing.row.account_id));
            assert!(!missing.observed_reward_archive(NOW).unwrap());
            assert!(
                !observed
                    .compare_after_c4(
                        &read.row.account_id,
                        &read.row,
                        true,
                        &active,
                        &missing,
                        NOW
                    )
                    .unwrap()
            );
            assert!(
                !observed
                    .compare_after_c4("foreign", &read.row, true, &active, &read, NOW)
                    .unwrap()
            );
            assert!(read == prior);
        }
    }
}
