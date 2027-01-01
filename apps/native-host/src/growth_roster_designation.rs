//! A032 fixed fd72 CharacterList growth-roster designation comparison only.
//! Original actual #661 head4354a60e, run52752976338/job163274300899.
//! Detached pure model: not registered and contains no store or live entry.
//! The future caller must independently prove the actual authenticated owner,
//! actual emitted roster, exact physical indexed singleton, and operator generation
//! under locks. No Town/C4, acceleration choice/progress, reward or deletion.
use crate::{
    activity_control::ActivitySnapshot,
    growth_gate_denial::RefusalProfile,
    journey_schedule::JourneySchedule,
    live_activity_schedule::LiveActivityView,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const EVENT: u32 = 368;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    raw: ActivitySnapshot,
    view: LiveActivityView,
    profile: RefusalProfile,
}
impl Observation {
    pub(crate) fn checked(raw: &str, view: &LiveActivityView) -> Option<Self> {
        let parsed_schedule = JourneySchedule::from_shared_json(raw).ok()?;
        let raw = ActivitySnapshot::parse(raw).ok()?;
        let profile = RefusalProfile::from_snapshot(&raw);
        if view.rejected
            || parsed_schedule != view.schedule
            || profile == RefusalProfile::Unsupported
            || view.schedule.growth_refusal_profile != profile
        {
            return None;
        }
        Some(Self {
            raw,
            view: view.clone(),
            profile,
        })
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.profile == RefusalProfile::Closed
    }
}

/// A detached projection of the particular original-tested scope. Future
/// indexed read must transport only own bounded role/registration, actual
/// stable world/account digests and own typed zero Cera, no credential or
/// unrelated globals/role payload.
#[derive(Clone, PartialEq)]
pub(crate) struct OwnerView {
    pub(crate) revision: i64,
    pub(crate) account: String,
    pub(crate) row: CharacterRecord,
    pub(crate) own_registration: Option<Value>,
    pub(crate) own_cera: Option<i64>,
    pub(crate) physical_role_cera: i64,
}

impl std::fmt::Debug for OwnerView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OwnerView(redacted)")
    }
}

pub(crate) struct Context<'a> {
    pub(crate) view: &'a OwnerView,
    pub(crate) roster: &'a [CharacterRecord],
    pub(crate) verified_account: &'a str,
    pub(crate) observation: &'a Observation,
    pub(crate) actual_character_list: bool,
    pub(crate) actual_roster_sent: bool,
    pub(crate) selected_none: bool,
}

/// Private planned image. The next verified writer must bind its complete
/// exact prior and generation to an actual owner and trusted host clock,
/// then prove the one exact durable world CAS before returning positive
/// packets. This type itself provides no store or session authority.
#[derive(Clone, PartialEq)]
pub(crate) struct NewRegistration {
    prior: OwnerView,
    image: Value,
}
impl std::fmt::Debug for NewRegistration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewRegistration(redacted)")
    }
}
impl NewRegistration {
    pub(crate) fn prior(&self) -> &OwnerView {
        &self.prior
    }
    pub(crate) fn image(&self) -> &Value {
        &self.image
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Plan {
    Rejected,
    Existing,
    First(Box<NewRegistration>),
}

/// Source-derived business subject, independent of current-owner/session authority.
pub(crate) fn supported_designation_role(row: &CharacterRecord) -> bool {
    if row.level == 1 {
        return true;
    }
    if row.level != 2 || row.job != 2 {
        return false;
    }
    let Ok(state) = row.state() else {
        return false;
    };
    let no_quests = |key| {
        state
            .get(key)
            .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
    };
    state.get("grow_type").and_then(Value::as_u64) == Some(1)
        && state.get("tutorial_finished").and_then(Value::as_bool) == Some(true)
        && state.get("exp").and_then(Value::as_u64) == Some(1000)
        && row.effective_experience().ok() == Some(1000)
        && no_quests("accepted_quests")
        && no_quests("completed_quests")
        && state.get("blade_song").is_none()
        && state.get("cera").is_none_or(|v| v.as_i64() == Some(0))
}

pub(super) fn source_image(owner: &str, role: u16, initial_level: u8, at: i64) -> Value {
    json!({
        "AccountId": owner,
        "Revision": 1,
        "CharId": role,
        "RosterIndex": 0,
        "InitialLevel": initial_level,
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
    })
}

pub(crate) fn exact_request(body: &[u8]) -> Option<u32> {
    if body.len() != 16
        || body[..4] != EVENT.to_le_bytes()
        || body[4..8] != 1u32.to_le_bytes()
        || body[12..16] != 0u32.to_le_bytes()
    {
        return None;
    }
    Some(u32::from_le_bytes(body[8..12].try_into().ok()?))
}

pub(crate) fn plan(
    request: &[u8],
    context: &Context<'_>,
    trusted_now_seconds: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(index) = exact_request(request) else {
        return Ok(None);
    };
    let view = context.view;
    let row = &view.row;
    let state = row.state()?;
    if !context.actual_character_list
        || !context.actual_roster_sent
        || !context.selected_none
        || trusted_now_seconds <= 0
        || view.revision <= 0
        || view.revision == i64::MAX
        || context.verified_account.is_empty()
        || context.verified_account != view.account
        || row.account_id != view.account
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || context.roster != std::slice::from_ref(row)
        || view.physical_role_cera != 0
        || view.own_cera.is_some_and(|cera| cera != 0)
        || state.get("grow_type").and_then(Value::as_u64) != Some(1)
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
    {
        return Ok(None);
    }
    if let Some(existing) = &view.own_registration {
        let Some(at) = existing.get("RegisteredAt").and_then(Value::as_i64) else {
            return Ok(None);
        };
        if at <= 0
            || at > trusted_now_seconds
            || crate::journey::service_day(at)? != crate::journey::service_day(trusted_now_seconds)?
            || view.own_cera != Some(0)
            || *existing != source_image(&view.account, row.id, row.level, at)
        {
            // Broader historical/progression/other participant state is
            // intentionally held, never overwritten or re-awarded.
            return Ok(None);
        }
        return Ok(Some(
            if context.observation.profile == RefusalProfile::Closed || index != 0 {
                Plan::Rejected
            } else {
                Plan::Existing
            },
        ));
    }
    if view.own_cera.is_some() {
        // The actual original initial registration proved missing own zero;
        // already-present initial wallet is a separate unverified case.
        return Ok(None);
    }
    if context.observation.profile == RefusalProfile::Closed || index != 0 {
        return Ok(Some(Plan::Rejected));
    }
    Ok(Some(Plan::First(Box::new(NewRegistration {
        prior: view.clone(),
        image: source_image(&view.account, row.id, row.level, trusted_now_seconds),
    }))))
}

/// Fixed source N1588/ACK681 projection only. Future first transition may
/// emit success only after exact known durable commit. This detached model
/// never sends a packet or applies any state.
pub(crate) fn reply(success: bool) -> Vec<EntryPacket> {
    reply_for_initial_level(success, 1)
}
pub(crate) fn reply_for_initial_level(success: bool, initial_level: u16) -> Vec<EntryPacket> {
    let mut ack = vec![0u8; if success { 45 } else { 47 }];
    ack[0] = u8::from(success);
    let mut packets = Vec::with_capacity(2);
    if success {
        ack[1..5].copy_from_slice(&EVENT.to_le_bytes());
        packets.push(EntryPacket {
            class: 0,
            opcode: 1588,
            body: {
                let mut body = vec![0, 1, 0, 0, 0, 0, 0, 0, 0];
                body[6..8].copy_from_slice(&initial_level.to_le_bytes());
                body
            },
            compressed: false,
        });
    } else {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..7].copy_from_slice(&EVENT.to_le_bytes());
    }
    packets.push(EntryPacket {
        class: 1,
        opcode: 681,
        body: ack,
        compressed: false,
    });
    packets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> OwnerView {
        OwnerView {
            revision: 2,
            account: "fixture_owner".into(),
            row: CharacterRecord {
                id: 1,
                account_id: "fixture_owner".into(),
                slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 2,
                state_json: json!({"grow_type":1}).to_string(),
                favorite_slot: 0,
                other: Default::default(),
            },
            own_registration: None,
            own_cera: None,
            physical_role_cera: 0,
        }
    }
    fn config(active: bool) -> String {
        json!({"Revision":1,"MasterEnabled":active,"Events":[
            {"Id":2107,"Name":"成长加速作战","Enabled":active},
            {"Id":2403,"Name":"其他","Enabled":false}
        ]})
        .to_string()
    }
    fn observation(active: bool) -> Observation {
        let raw = config(active);
        let view = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&raw).unwrap(),
            generation: 1,
            rejected: false,
        };
        Observation::checked(&raw, &view).unwrap()
    }
    fn request(index: u32) -> [u8; 16] {
        let mut v = [0u8; 16];
        v[..4].copy_from_slice(&368u32.to_le_bytes());
        v[4..8].copy_from_slice(&1u32.to_le_bytes());
        v[8..12].copy_from_slice(&index.to_le_bytes());
        v
    }
    fn context<'a>(view: &'a OwnerView, observation: &'a Observation) -> Context<'a> {
        Context {
            view,
            roster: std::slice::from_ref(&view.row),
            verified_account: &view.account,
            observation,
            actual_character_list: true,
            actual_roster_sent: true,
            selected_none: true,
        }
    }
    #[test]
    fn observed_natural_lv2_business_subject_only() {
        let mut v = fixture();
        assert!(supported_designation_role(&v.row));
        v.row.level = 2;
        assert!(!supported_designation_role(&v.row));
        v.row.state_json =
            json!({"level":2,"job":2,"grow_type":1,"tutorial_finished":true,"exp":1000})
                .to_string();
        assert!(supported_designation_role(&v.row));
        let good = v.row.clone();
        for (key, bad) in [
            ("exp", json!(1001)),
            ("tutorial_finished", json!(false)),
            ("grow_type", json!(0)),
            ("accepted_quests", json!([3145])),
            ("cera", json!(1)),
        ] {
            let mut state = good.state().unwrap();
            state[key] = bad;
            v.row.state_json = state.to_string();
            assert!(!supported_designation_role(&v.row));
        }
        v.row = good;
        let obs = observation(true);
        assert_eq!(plan(&request(0), &context(&v, &obs), 100).unwrap(), None);
        assert_eq!(
            reply_for_initial_level(true, 2)[0].body,
            [0, 1, 0, 0, 0, 0, 2, 0, 0]
        );
    }
    #[test]
    fn source_image_level_is_observed_and_live_scope_unchanged() {
        let mut view = fixture();
        let expected1 = source_image(&view.account, view.row.id, 1, 100);
        view.row.level = 2;
        let actual2 = source_image(&view.account, view.row.id, view.row.level, 100);
        let mut expected2 = expected1.clone();
        expected2["InitialLevel"] = json!(2);
        assert_eq!(actual2, expected2);
        assert_ne!(actual2, expected1);
        let old_reply = reply(true);
        let lv2_reply = reply_for_initial_level(true, 2);
        assert_eq!(old_reply[0].body, [0, 1, 0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(lv2_reply[0].body, [0, 1, 0, 0, 0, 0, 2, 0, 0]);
        assert_eq!(old_reply[1].body, lv2_reply[1].body);
        assert_eq!(
            reply(false)[0].body,
            reply_for_initial_level(false, 2)[0].body
        );

        let obs = observation(true);
        assert_eq!(plan(&request(0), &context(&view, &obs), 100).unwrap(), None);
    }
    #[test]
    fn original_exact_first_image_repeat_and_no_progress() {
        let mut view = fixture();
        let obs = observation(true);
        let initial = view.clone();
        let Plan::First(image) = plan(&request(0), &context(&view, &obs), 100)
            .unwrap()
            .unwrap()
        else {
            panic!("exact original first plan missing");
        };
        assert_eq!(image.prior(), &initial);
        assert_eq!(view, initial);
        assert_eq!(image.image()["CharId"], 1);
        assert_eq!(image.image()["RegisteredAt"], 100);
        assert_eq!(image.image()["Revision"], 1);
        assert_eq!(image.image()["InitialLevel"], 1);
        assert_eq!(image.image()["RequiresAccelerationChoice"], true);
        assert_eq!(image.image()["AccelerationConfirmed"], false);
        assert_eq!(image.image()["GrowthWelcomePending"], true);
        assert_eq!(image.image()["FirstRewardSent"], false);
        assert_eq!(image.image()["AdditionalCharacters"], Value::Null);
        let missions = image.image()["Missions"].as_array().unwrap();
        assert_eq!(missions.len(), 100);
        for (i, m) in missions.iter().enumerate() {
            assert_eq!(*m, json!({"Id":i,"Progress":0,"Claimed":false}));
        }
        assert_eq!(image.image()["ClaimedLevelReward"], 0);
        assert_eq!(image.image()["TrainLevel"], 0);
        assert_eq!(image.image()["TrainExp"], 0);
        assert_eq!(image.image()["GrowthEntries"], json!({}));
        // This is a synthetic pure postimage check only, not a SQL write.
        view.own_registration = Some(image.image().clone());
        view.own_cera = Some(0);
        assert_eq!(
            plan(&request(0), &context(&view, &obs), 101).unwrap(),
            Some(Plan::Existing)
        );
        assert_eq!(plan(&request(0), &context(&view, &obs), 99).unwrap(), None);
        assert_eq!(
            plan(&request(0), &context(&view, &obs), 86_501).unwrap(),
            None
        );
        assert_eq!(
            plan(&request(0), &context(&view, &observation(false)), 101).unwrap(),
            Some(Plan::Rejected)
        );
        let mut progressed = view.clone();
        progressed.own_registration.as_mut().unwrap()["FirstRewardSent"] = json!(true);
        assert_eq!(
            plan(&request(0), &context(&progressed, &obs), 101).unwrap(),
            None
        );
    }
    #[test]
    fn original_exact_closed_invalid_and_reply_bytes() {
        let view = fixture();
        for index in [0, 1, u32::MAX] {
            assert_eq!(
                plan(&request(index), &context(&view, &observation(false)), 100).unwrap(),
                Some(Plan::Rejected)
            );
        }
        for index in [1, u32::MAX] {
            assert_eq!(
                plan(&request(index), &context(&view, &observation(true)), 100).unwrap(),
                Some(Plan::Rejected)
            );
        }
        let success = reply(true);
        let mut expected = vec![1, 112, 1, 0, 0];
        expected.resize(45, 0);
        assert_eq!(success.len(), 2);
        assert_eq!(
            (
                success[0].class,
                success[0].opcode,
                success[0].body.as_slice()
            ),
            (0, 1588, &[0, 1, 0, 0, 0, 0, 1, 0, 0][..])
        );
        assert_eq!(success[1].body, expected);
        assert_eq!((success[1].class, success[1].opcode), (1, 681));
        let failure = reply(false);
        let mut expected = vec![0, 19, 0, 112, 1, 0, 0];
        expected.resize(47, 0);
        assert_eq!(failure.len(), 1);
        assert_eq!((failure[0].class, failure[0].opcode), (1, 681));
        assert_eq!(failure[0].body, expected);
        assert!(success.iter().chain(failure.iter()).all(|p| !p.compressed));
    }
    #[test]
    fn no_unproved_roster_owner_current_profile_or_currency() {
        let view = fixture();
        let obs = observation(true);
        let mut ctx = context(&view, &obs);
        ctx.actual_roster_sent = false;
        assert_eq!(plan(&request(0), &ctx, 100).unwrap(), None);
        ctx.actual_roster_sent = true;
        ctx.selected_none = false;
        assert_eq!(plan(&request(0), &ctx, 100).unwrap(), None);
        ctx.selected_none = true;
        ctx.actual_character_list = false;
        assert_eq!(plan(&request(0), &ctx, 100).unwrap(), None);
        ctx.actual_character_list = true;
        ctx.verified_account = "fixture_other";
        assert_eq!(plan(&request(0), &ctx, 100).unwrap(), None);
        let mut other = view.clone();
        other.own_cera = Some(1);
        assert_eq!(
            plan(&request(0), &context(&other, &obs), 100).unwrap(),
            None
        );
        other.own_cera = Some(0);
        assert_eq!(
            plan(&request(0), &context(&other, &obs), 100).unwrap(),
            None
        );
        let mut malformed = request(0);
        malformed[12] = 1;
        assert_eq!(plan(&malformed, &context(&view, &obs), 100).unwrap(), None);
        let raw = config(true);
        let mut changed = obs.view.clone();
        changed.schedule.revision += 1;
        assert!(Observation::checked(&raw, &changed).is_none());
        changed = obs.view.clone();
        changed.rejected = true;
        assert!(Observation::checked(&raw, &changed).is_none());
        let mut mixed: Value = serde_json::from_str(&raw).unwrap();
        mixed["Events"][1]["Enabled"] = json!(true);
        let mixed = mixed.to_string();
        let view = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&mixed).unwrap(),
            generation: 2,
            rejected: false,
        };
        assert!(Observation::checked(&mixed, &view).is_none());
    }
}

#[path = "growth_roster_prior_zero.rs"]
pub(crate) mod prior_zero;
