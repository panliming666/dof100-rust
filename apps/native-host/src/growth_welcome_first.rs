//! A030 fixed fd72 first growth welcome source model. Original #706
//! actual e8d67b0/run52776504117/job163354266524. Detached private
//! comparator only: no authorization, runtime selection, SQL, packet send,
//! conversion/level progression/attachment claim or generic mail writer.
//! The future sole caller must independently prove actual current same-day
//! selected owner, real A032 first registration and exact physical prior.
#[path = "growth_welcome_admission.rs"]
pub(crate) mod admission;
use crate::{
    growth_roster_designation::Observation,
    journey::service_day,
    mailbox::default_document,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const BOX_ID: u32 = 490025807;
const TITLE: &str = "成长加速作战！";
const MAIL_BODY: &str = "[成长加速作战！]活动奖励已送达， 请注意查收。";
const EXPIRE_SECONDS: i64 = 30 * 86400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveKind {
    Pending,
    Retained,
    Rewarded(level20_archive::Tier),
}

/// Immutable comparison only. This is intentionally not a writer proof.
/// The future caller must independently obtain the actual current owner,
/// indexed bounded persisted row and full exact doc under existing locks.
pub(crate) struct OwnView<'a> {
    pub(crate) row: &'a CharacterRecord,
    pub(crate) owner: &'a str,
    pub(crate) world_revision: i64,
    pub(crate) own_cera: i64,
    pub(crate) registration: &'a Value,
    pub(crate) document: &'a JourneyDocument,
    pub(crate) current_owner_verified: bool,
}

fn canonical_pending(owner: &str, role: u16, level: u8, at: i64) -> Value {
    crate::growth_roster_designation::source_image(owner, role, level, at)
}

fn canonical_sent(
    owner: &str,
    role: u16,
    level: u8,
    registered: i64,
    first_info_pending: bool,
) -> Value {
    let mut value = canonical_pending(owner, role, level, registered);
    value["Revision"] = json!(if first_info_pending { 2 } else { 3 });
    value["FirstRewardSent"] = json!(true);
    value["GrowthWelcomePending"] = json!(false);
    value["InfoFirstPending"] = json!(first_info_pending);
    value
}

fn canonical_confirmed_lv2(owner: &str, role: u16, registered: i64) -> Value {
    let mut value = canonical_sent(owner, role, 2, registered, false);
    value["Revision"] = json!(4);
    value["AccelerationConfirmed"] = json!(true);
    value
}

/// XP, fatigue and quests keep changing after the level reward. Compare
/// the immutable registration and mail separately from these live fields.
fn campaign_progress(row: &CharacterRecord, state: &Value) -> bool {
    if row.slot != 0
        || !(20..=86).contains(&row.level)
        || state.get("job").is_some_and(|job| *job != row.job)
    {
        return false;
    }
    let Ok(Some(book)) = crate::campaign86::configured() else {
        return false;
    };
    let Some(limit) = state.get("fatigue_limit").map_or(Some(156), Value::as_u64) else {
        return false;
    };
    if limit > u64::from(u16::MAX) || state["fatigue"].as_u64().is_none_or(|f| f > limit) {
        return false;
    }
    let Ok(catalog) = crate::quests::NativeQuestCatalog::pinned() else {
        return false;
    };
    let mut seen = std::collections::BTreeSet::new();
    let valid = ["accepted_quests", "completed_quests"].iter().all(|field| {
        state.get(*field).is_none_or(|list| {
            list.as_array().is_some_and(|ids| {
                ids.iter().all(|value| {
                    let Some(id) = value.as_u64().and_then(|n| u32::try_from(n).ok()) else {
                        return false;
                    };
                    seen.insert(id)
                        && catalog.knows_quest(id)
                        && book
                            .nodes
                            .get(&id)
                            .is_none_or(|node| node.level <= row.level)
                })
            })
        })
    });
    if !valid {
        return false;
    }
    match state["grow_type"].as_u64() {
        Some(1) => true,
        // Job 2 branch 1 gains stage 1 from the Northmyre hand-in. Do not
        // mask the high nibble: another career or an unearned stage must
        // never inherit this registration. Recheck the branch prerequisites
        // without the completed quest itself (mutually exclusive choices).
        Some(0x11) if row.job == 2 && row.level >= 50 => {
            const FIRST_AWAKENING: u32 = 3378;
            let Ok(done) = crate::quests::ids(state, "completed_quests") else {
                return false;
            };
            let mut previous = done.into_iter().collect::<std::collections::BTreeSet<_>>();
            previous.remove(&FIRST_AWAKENING)
                && book.nodes.contains_key(&FIRST_AWAKENING)
                && catalog.awakening(FIRST_AWAKENING) == 1
                && catalog.requirements_state(FIRST_AWAKENING, &previous)
        }
        _ => false,
    }
}

/// InitialLevel is immutable. A settled acceleration character can only
/// resume the existing confirmed registration, never designate or earn it again.
pub(crate) fn progressed(row: &CharacterRecord) -> bool {
    if row.job != 2 {
        return false;
    }
    let Ok(state) = row.state() else {
        return false;
    };
    let Some(exp) = state["exp"].as_u64() else {
        return false;
    };
    state["level"] == row.level
        && state["tutorial_finished"] == true
        && dof100_domain::native_level_progression::level_for_experience(exp) == row.level
        && (state["grow_type"] == 1
            && matches!(row.level, 5 | 10 | 17 | 20)
            && ["accepted_quests", "completed_quests"].iter().all(|k| {
                state
                    .get(*k)
                    .is_none_or(|q| q.as_array().is_some_and(Vec::is_empty))
            })
            || campaign_progress(row, &state))
        && state.get("blade_song").is_none()
}

pub(crate) fn welcome_role(row: &CharacterRecord) -> bool {
    // All roster/SQL/C4 readers share this gate. Only an existing confirmed
    // registration can use the campaign branch of progressed().
    row.job == 2
        && (crate::growth_roster_designation::supported_designation_role(row)
            && row.state().is_ok_and(|s| s["grow_type"] == 1)
            || progressed(row))
}

pub(crate) fn registration_level(row: &CharacterRecord, revision: i64) -> u8 {
    if revision == 4 && progressed(row) {
        2
    } else {
        row.level
    }
}

fn known_owner(view: &OwnView<'_>, now: i64) -> Result<Option<i64>, StoreError> {
    if !view.current_owner_verified
        || view.owner.is_empty()
        || view.world_revision <= 0
        || view.own_cera != 0
        || view.row.id == 0
        || view.row.account_id != view.owner
        || view.row.slot != 0
        || !welcome_role(view.row)
        || view.row.job != 2
        || now <= 0
    {
        return Ok(None);
    }
    let physical = view.row.state()?;
    if physical.get("blade_song").is_some()
        || physical
            .get("cera")
            .is_some_and(|value| value.as_i64() != Some(0))
    {
        return Ok(None);
    }
    let Some(registered) = view
        .registration
        .get("RegisteredAt")
        .and_then(Value::as_i64)
    else {
        return Ok(None);
    };
    if registered <= 0 || registered > now || service_day(registered)? != service_day(now)? {
        return Ok(None);
    }
    Ok(Some(registered))
}

fn exact_empty_document(document: &JourneyDocument) -> bool {
    match (&document.document, document.revision) {
        (None, 0) => true,
        (Some(value), revision) if revision > 0 => *value == default_document(),
        _ => false,
    }
}

fn expected_mail(owner: &str, role: u16, created: i64, expires: i64) -> Value {
    json!({
        "Id":1,"ToCharId":role,"ToAccount":owner,"Sender":TITLE,"Title":TITLE,"Body":MAIL_BODY,
        "Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":BOX_ID,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
    })
}

fn expected_document(owner: &str, role: u16, created: i64, expires: i64) -> Value {
    let mut value = default_document();
    value["NextId"] = json!(2);
    value["BladeSongDeliveries"][format!("{owner}/welcome")] = json!("");
    value["Mails"] = json!([expected_mail(owner, role, created, expires)]);
    value
}

/// Only exact source pending/default or exact retained one source first
/// welcome, including the exact natural Lv2 confirmed retained image. No
/// partial recovery, later gifts, claimed mail or foreign rows. Settled roles
/// must retain the original confirmed registration and consistent experience.
pub(crate) fn classify(view: &OwnView<'_>, now: i64) -> Result<Option<ArchiveKind>, StoreError> {
    let Some(registered) = known_owner(view, now)? else {
        return Ok(None);
    };
    if let Some(tier) = level20_archive::recognize(view, now)? {
        return Ok(Some(ArchiveKind::Rewarded(tier)));
    }
    if progressed(view.row)
        && *view.registration != canonical_confirmed_lv2(view.owner, view.row.id, registered)
    {
        return Ok(None);
    }
    if *view.registration == canonical_pending(view.owner, view.row.id, view.row.level, registered)
    {
        return Ok(exact_empty_document(view.document).then_some(ArchiveKind::Pending));
    }
    let exact_unconfirmed = *view.registration
        == canonical_sent(view.owner, view.row.id, view.row.level, registered, false);
    let exact_confirmed_lv2 = (view.row.level == 2 || progressed(view.row))
        && *view.registration == canonical_confirmed_lv2(view.owner, view.row.id, registered);
    if (!exact_unconfirmed && !exact_confirmed_lv2) || view.document.revision <= 0 {
        return Ok(None);
    }
    let Some(document) = view.document.document.as_ref() else {
        return Ok(None);
    };
    let Some(mails) = document.get("Mails").and_then(Value::as_array) else {
        return Ok(None);
    };
    let [mail] = mails.as_slice() else {
        return Ok(None);
    };
    let (Some(created), Some(expires)) = (
        mail.get("CreatedAt").and_then(Value::as_i64),
        mail.get("ExpiresAt").and_then(Value::as_i64),
    ) else {
        return Ok(None);
    };
    let Some(expiry_base) = expires.checked_sub(EXPIRE_SECONDS) else {
        return Ok(None);
    };
    if created < registered
        || expiry_base < created
        || expiry_base > now
        || service_day(created)? != service_day(now)?
        || service_day(expiry_base)? != service_day(now)?
        || *document != expected_document(view.owner, view.row.id, created, expires)
    {
        return Ok(None);
    }
    Ok(Some(ArchiveKind::Retained))
}

/// First source expected result only, not a capability. Source first writes
/// one mail+delivery receipt, then separate world marks Rev2 and Rev3 after
/// the welcome and info. A future atomic native implementation may preserve
/// the exact final state; it must not claim source partial-prefix fault
/// parity or infer a repair from an arbitrary pending/receipt combination.
#[derive(Clone, PartialEq)]
pub(crate) struct FirstWelcome {
    pub(crate) world_before: i64,
    pub(crate) world_after_first: i64,
    pub(crate) world_after_info: i64,
    pub(crate) registration_before: Value,
    pub(crate) registration_after_first: Value,
    pub(crate) registration_after_info: Value,
    pub(crate) document_before: JourneyDocument,
    pub(crate) document_after: JourneyDocument,
}
impl std::fmt::Debug for FirstWelcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FirstWelcome(redacted)")
    }
}

/// Time parameters in this detached comparator are source-shaped actual
/// host samples to be supplied only by a future sealed in-lock caller.
/// No clock override or caller-chosen timestamp can be registered live.
pub(crate) fn first_expected(
    view: &OwnView<'_>,
    profile: &Observation,
    created: i64,
    expiry_base: i64,
) -> Result<Option<FirstWelcome>, StoreError> {
    if profile.is_closed()
        || created > expiry_base
        || classify(view, created)? != Some(ArchiveKind::Pending)
        || service_day(created)? != service_day(expiry_base)?
    {
        return Ok(None);
    }
    let registered = view.registration["RegisteredAt"]
        .as_i64()
        .ok_or(StoreError::InvalidRecord)?;
    let world_after_first = view
        .world_revision
        .checked_add(1)
        .ok_or(StoreError::InvalidRecord)?;
    let world_after_info = world_after_first
        .checked_add(1)
        .ok_or(StoreError::InvalidRecord)?;
    let doc_revision = view
        .document
        .revision
        .checked_add(1)
        .ok_or(StoreError::InvalidRecord)?;
    let expires = expiry_base
        .checked_add(EXPIRE_SECONDS)
        .ok_or(StoreError::InvalidRecord)?;
    Ok(Some(FirstWelcome {
        world_before: view.world_revision,
        world_after_first,
        world_after_info,
        registration_before: view.registration.clone(),
        registration_after_first: canonical_sent(
            view.owner,
            view.row.id,
            view.row.level,
            registered,
            true,
        ),
        registration_after_info: canonical_sent(
            view.owner,
            view.row.id,
            view.row.level,
            registered,
            false,
        ),
        document_before: view.document.clone(),
        document_after: JourneyDocument {
            revision: doc_revision,
            document: Some(expected_document(view.owner, view.row.id, created, expires)),
        },
    }))
}

/// Only source first/repeated selected nonconverted info bodies. Future
/// sender needs known committed first or independently-read exact retained
/// archive + current active profile; no general growth state projection.
pub(crate) fn info_packets(first: bool) -> Vec<EntryPacket> {
    let mut info = vec![0u8; 43];
    info[0] = 1;
    info[4] = u8::from(!first);
    vec![
        EntryPacket {
            class: 0,
            opcode: 1589,
            body: info,
            compressed: false,
        },
        EntryPacket {
            class: 0,
            opcode: 2085,
            body: vec![0; 808],
            compressed: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, live_activity_schedule::LiveActivityView};
    const NOW: i64 = 1_800_000_000;
    fn row() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"cera":0}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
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
    fn view<'a>(
        row: &'a CharacterRecord,
        registration: &'a Value,
        document: &'a JourneyDocument,
    ) -> OwnView<'a> {
        OwnView {
            row,
            owner: &row.account_id,
            world_revision: 9,
            own_cera: 0,
            registration,
            document,
            current_owner_verified: true,
        }
    }
    #[test]
    fn settled_character_requires_original_confirmed_registration() {
        let mut r = row();
        r.level = 20;
        let mut state = json!({"level":20,"tutorial_finished":true,"exp":1219958,"grow_type":1});
        r.state_json = state.to_string();
        let registration = canonical_confirmed_lv2(&r.account_id, r.id, NOW - 10);
        let doc = JourneyDocument {
            revision: 1,
            document: Some(expected_document(
                &r.account_id,
                r.id,
                NOW - 5,
                NOW - 5 + EXPIRE_SECONDS,
            )),
        };
        assert_eq!(
            classify(&view(&r, &registration, &doc), NOW).unwrap(),
            Some(ArchiveKind::Retained)
        );
        assert!(!crate::growth_roster_designation::supported_designation_role(&r));
        for key in [
            "InitialLevel",
            "Revision",
            "AccelerationConfirmed",
            "CharId",
        ] {
            let mut bad = registration.clone();
            bad[key] = json!(0);
            assert_eq!(classify(&view(&r, &bad, &doc), NOW).unwrap(), None);
        }
        state["exp"] = json!(1000);
        r.state_json = state.to_string();
        assert!(!progressed(&r));
    }

    #[test]
    fn exact_original_first_only_two_flags_one_mail_receipt() {
        let row = row();
        let pending = canonical_pending(&row.account_id, row.id, row.level, NOW - 10);
        let empty = JourneyDocument {
            revision: 0,
            document: None,
        };
        let v = view(&row, &pending, &empty);
        assert_eq!(classify(&v, NOW).unwrap(), Some(ArchiveKind::Pending));
        assert_eq!(
            first_expected(&v, &observation(false), NOW, NOW).unwrap(),
            None
        );
        let result = first_expected(&v, &observation(true), NOW, NOW + 1)
            .unwrap()
            .unwrap();
        assert_eq!(result.world_before, 9);
        assert_eq!(
            (result.world_after_first, result.world_after_info),
            (10, 11)
        );
        assert_eq!(result.registration_before, pending);
        assert_eq!(result.registration_after_first["Revision"], 2);
        assert_eq!(result.registration_after_first["InfoFirstPending"], true);
        assert_eq!(result.registration_after_info["Revision"], 3);
        assert_eq!(result.registration_after_info["InfoFirstPending"], false);
        assert_eq!(
            result.registration_after_info["GrowthWelcomePending"],
            false
        );
        assert_eq!(result.registration_after_info["FirstRewardSent"], true);
        assert_eq!(
            result.registration_after_info["AccelerationConfirmed"],
            false
        );
        assert_eq!(result.registration_after_info["ClaimedLevelReward"], 0);
        assert_eq!(result.document_before, empty);
        assert_eq!(result.document_after.revision, 1);
        let doc = result.document_after.document.as_ref().unwrap();
        assert_eq!(doc["BladeSongDeliveries"]["fixture_owner/welcome"], "");
        assert_eq!(
            doc["Mails"][0]["Items"],
            json!([{"RawItem":null,"Transfer":null,"ItemId":490025807,"Count":1,"Claimed":false}])
        );
        assert_eq!(doc["Mails"][0]["ExpiresAt"], NOW + 1 + EXPIRE_SECONDS);
        let retained = view(
            &row,
            &result.registration_after_info,
            &result.document_after,
        );
        assert_eq!(
            classify(&retained, NOW + 1).unwrap(),
            Some(ArchiveKind::Retained)
        );
        assert_eq!(
            first_expected(&retained, &observation(true), NOW + 1, NOW + 1).unwrap(),
            None
        );
    }
    #[test]
    fn no_unverified_owner_partial_flags_claimed_mail_or_other_day() {
        let row = row();
        let pending = canonical_pending(&row.account_id, row.id, row.level, NOW - 10);
        let empty = JourneyDocument {
            revision: 1,
            document: Some(default_document()),
        };
        let v = view(&row, &pending, &empty);
        let result = first_expected(&v, &observation(true), NOW, NOW)
            .unwrap()
            .unwrap();
        let mut unverified = view(&row, &pending, &empty);
        unverified.current_owner_verified = false;
        assert_eq!(classify(&unverified, NOW).unwrap(), None);
        let mut foreign = view(&row, &pending, &empty);
        foreign.owner = "fixture_other";
        assert_eq!(classify(&foreign, NOW).unwrap(), None);
        assert_eq!(classify(&v, NOW + 86400).unwrap(), None);
        let partial = view(
            &row,
            &result.registration_after_first,
            &result.document_after,
        );
        assert_eq!(classify(&partial, NOW).unwrap(), None);
        let mut changed = result.document_after.clone();
        changed.document.as_mut().unwrap()["Mails"][0]["Claimed"] = json!(true);
        assert_eq!(
            classify(&view(&row, &result.registration_after_info, &changed), NOW).unwrap(),
            None
        );
        let mut changed = result.document_after.clone();
        changed.document.as_mut().unwrap()["BladeSongDeliveries"]["fixture_other/welcome"] =
            json!("");
        assert_eq!(
            classify(&view(&row, &result.registration_after_info, &changed), NOW).unwrap(),
            None
        );
        assert_eq!(
            classify(&view(&row, &pending, &result.document_after), NOW).unwrap(),
            None
        );
    }
    #[test]
    fn exact_original_first_and_repeat_info_only() {
        for first in [true, false] {
            let packets = info_packets(first);
            assert_eq!(packets.len(), 2);
            let mut info = vec![0u8; 43];
            info[0] = 1;
            info[4] = u8::from(!first);
            assert_eq!(
                (
                    packets[0].class,
                    packets[0].opcode,
                    packets[0].body.as_slice()
                ),
                (0, 1589, info.as_slice())
            );
            assert_eq!(
                (
                    packets[1].class,
                    packets[1].opcode,
                    packets[1].body.as_slice()
                ),
                (0, 2085, &[0u8; 808][..])
            );
            assert!(packets.iter().all(|p| !p.compressed));
        }
    }

    #[test]
    fn designation_and_welcome_share_exact_source_initial_member_image() {
        // Frozen source-format value comparison only. No actual account,
        // role, registration, welcome, time sampling, or write occurs.
        for (owner, role, level, at) in [
            ("fixture-one", 7u16, 1u8, 123456i64),
            ("fixture-two", 251u16, 2u8, 654321i64),
        ] {
            let expected = json!({
                "AccountId": owner,
                "Revision": 1,
                "CharId": role,
                "RosterIndex": 0,
                "InitialLevel": level,
                "RegisteredAt": at,
                "RequiresAccelerationChoice": true,
                "AccelerationConfirmed": false,
                "AccelerationPrompt": 0,
                "AccelerationGuideManual": false,
                "AdditionalCharacters": null,
                "FirstRewardSent": false,
                "GrowthWelcomePending": true,
                "GuidePreference": false,
                "InfoFirstPending": true,
                "ClaimedLevelReward": 0,
                "Missions": (0..100).map(|id| json!({"Id":id,"Progress":0,"Claimed":false})).collect::<Vec<_>>(),
                "MissionDay": "",
                "MissionWeek": "",
                "GrowthEntryDay": "",
                "GrowthEntries": {},
                "TrainLevel": 0,
                "TrainExp": 0,
                "BadgeExchanges": []
            });
            assert_eq!(
                crate::growth_roster_designation::source_image(owner, role, level, at),
                expected
            );
            assert_eq!(canonical_pending(owner, role, level, at), expected);
        }
    }
}

#[path = "growth_welcome_level20_archive.rs"]
pub(crate) mod level20_archive;
