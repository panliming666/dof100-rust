//! A126 detached original closed WorldTree response only.
//! Fixed fd72 original #683 actual prior own first login and exact four
//! closed requests, no reward, mail, wallet, bag or new panel. No writer,
//! generic activity/claim route, registration or runtime integration.
use crate::{
    activity_control::ActivitySnapshot,
    festival::NativeFestivalCatalog,
    journey::{NativeJourneyCatalog, service_day},
    journey_schedule::JourneySchedule,
    live_activity_schedule::LiveActivityView,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use serde_json::{Value, json};

const EVENT: u32 = 4182;
const TEXT: &str = "精灵传说·世界树 · 本次未发奖，请核对任务进度和已领标记，已达标的未领任务可重试";

/// Exact raw/current typed isolated closed operator config, not a general
/// event/claim entitlement. Future actual bridge must independently prove
/// the current own ordinary ready endpoint, real day/week, and fresh
/// dedicated indexed own physical/document under existing locks.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ClosedProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
}
impl ClosedProfile {
    pub(crate) fn checked(raw: &str, live: &LiveActivityView) -> Option<Self> {
        if live.rejected || JourneySchedule::from_shared_json(raw).ok()? != live.schedule {
            return None;
        }
        let raw = ActivitySnapshot::parse(raw).ok()?;
        let entry = raw.events.iter().find(|e| e.id == EVENT as u16)?;
        if raw.revision != live.schedule.revision
            || raw.master_enabled
            || entry.enabled
            || entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || raw.events.iter().any(|e| e.enabled)
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || !live.schedule.world_tree_isolated_closed
            || live.schedule.world_tree_isolated_active
        {
            return None;
        }
        Some(Self {
            raw,
            live: live.clone(),
        })
    }
}

/// Dedicated future own view must derive these typed values from actual
/// indexed current singleton, not from a client or source fixture. No
/// raw account/credential or unrelated world payload here.
pub(crate) struct Context<'a> {
    pub(crate) row: &'a CharacterRecord,
    pub(crate) bound_account: &'a str,
    pub(crate) bound_role: u16,
    pub(crate) document: &'a JourneyDocument,
    pub(crate) world_revision: i64,
    pub(crate) actual_adventure_login_day: i32,
    pub(crate) actual_adventure_login_days: i64,
    pub(crate) profile: &'a ClosedProfile,
    pub(crate) actual_current_ordinary_ready: bool,
}

pub(crate) fn exact_request(body: &[u8]) -> bool {
    body.len() == 12
        && body[..4] == EVENT.to_le_bytes()
        && ((body[4..8] == 1u32.to_le_bytes() && body[8..12] == 4u32.to_le_bytes())
            || (body[4..8] == 2u32.to_le_bytes() && body[8..12] == 0u32.to_le_bytes()))
}

pub(crate) fn canonical_first(owner: &str, day: i32, week: i32) -> Result<Value, StoreError> {
    let mut doc = NativeJourneyCatalog::pinned()?.document(None)?;
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut festival = catalog.normalize_account(None)?;
    catalog.require_supported(&festival)?;
    let tree = &mut festival["Tree"];
    // These five values represent only the already actual existing first
    // login receipt. This detached comparator never writes the image.
    tree["Day"] = json!(day);
    tree["Week"] = json!(week);
    tree["LastLogin"] = json!(day);
    tree["LoginAll"] = json!(1);
    tree["LoginWeek"] = json!(1);
    doc["Festivals"][owner] = festival;
    Ok(doc)
}

pub(crate) fn plan_closed(
    request: &[u8],
    context: &Context<'_>,
    trusted_now_seconds: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !exact_request(request)
        || !context.actual_current_ordinary_ready
        || context.world_revision <= 0
        || context.row.id == 0
        || context.row.account_id.is_empty()
        || context.bound_role != context.row.id
        || context.bound_account != context.row.account_id
        || context.row.slot != 0
        || context.row.level != 1
        || context.row.job != 2
        || context
            .row
            .state()?
            .get("grow_type")
            .and_then(Value::as_u64)
            != Some(1)
        || !(1..=253_402_300_799).contains(&trusted_now_seconds)
        || context.profile.live.rejected
        || !context.profile.live.schedule.world_tree_isolated_closed
        || context.profile.live.schedule.world_tree_isolated_active
        || context.document.revision <= 0
    {
        return Ok(None);
    }
    let day = service_day(trusted_now_seconds)?;
    let Some(week) = day.checked_sub(3).map(|v| v / 7).filter(|v| *v > 0) else {
        return Ok(None);
    };
    if context.actual_adventure_login_day != day
        || context.actual_adventure_login_days < 1
        || context.document.document.as_ref()
            != Some(&canonical_first(&context.row.account_id, day, week)?)
    {
        // No other owner, mixed activity document, qualified/progressed
        // Tree, prior week, absent or malformed first fact may be inferred.
        return Ok(None);
    }
    // Exactly source closed refusal: detail, short feedback, then Fail19
    // with 12-byte original request echo. Nothing else and no database write.
    let mut ack = vec![0u8; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..15].copy_from_slice(request);
    Ok(Some(vec![
        EntryPacket {
            class: 0,
            opcode: 488,
            body: activity_body(TEXT, false)?,
            compressed: false,
        },
        EntryPacket {
            class: 0,
            opcode: 488,
            body: activity_body(TEXT, true)?,
            compressed: false,
        },
        EntryPacket {
            class: 1,
            opcode: 681,
            body: ack,
            compressed: false,
        },
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(enabled: bool) -> String {
        json!({"Revision":1,"MasterEnabled":enabled,"Events":[
            {"Id":4182,"Name":"精灵传说·世界树","Enabled":enabled},
            {"Id":2403,"Name":"其他","Enabled":false}
        ]})
        .to_string()
    }
    #[test]
    fn exact_closed_two_source_claim_shapes_only() {
        for (group, index) in [(1u32, 4u32), (2, 0)] {
            let body = [
                EVENT.to_le_bytes(),
                group.to_le_bytes(),
                index.to_le_bytes(),
            ]
            .concat();
            assert!(exact_request(&body));
        }
        for (group, index) in [(1u32, 0u32), (2, 4), (0, 0), (3, 0), (1, u32::MAX)] {
            let body = [
                EVENT.to_le_bytes(),
                group.to_le_bytes(),
                index.to_le_bytes(),
            ]
            .concat();
            assert!(!exact_request(&body));
        }
    }
    #[test]
    fn exact_current_closed_profile_not_mixed_or_active() {
        let raw = configuration(false);
        let view = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&raw).unwrap(),
            generation: 1,
            rejected: false,
        };
        assert!(ClosedProfile::checked(&raw, &view).is_some());
        let active = configuration(true);
        let view_active = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&active).unwrap(),
            generation: 2,
            rejected: false,
        };
        assert!(ClosedProfile::checked(&active, &view_active).is_none());
        let mut rejected = view.clone();
        rejected.rejected = true;
        assert!(ClosedProfile::checked(&raw, &rejected).is_none());
        assert!(ClosedProfile::checked(&raw, &view_active).is_none());
    }
    #[test]
    fn exact_source_closed_reply_and_owner_day_guards() {
        let now = 1_700_000_000;
        let day = service_day(now).unwrap();
        let week = (day - 3) / 7;
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let raw = configuration(false);
        let view = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&raw).unwrap(),
            generation: 1,
            rejected: false,
        };
        let profile = ClosedProfile::checked(&raw, &view).unwrap();
        let saved = JourneyDocument {
            revision: 1,
            document: Some(canonical_first(&row.account_id, day, week).unwrap()),
        };
        let mut ctx = Context {
            row: &row,
            bound_account: &row.account_id,
            bound_role: row.id,
            document: &saved,
            world_revision: 2,
            actual_adventure_login_day: day,
            actual_adventure_login_days: 1,
            profile: &profile,
            actual_current_ordinary_ready: true,
        };
        for (group, index) in [(1u32, 4u32), (2, 0)] {
            let request = [
                EVENT.to_le_bytes(),
                group.to_le_bytes(),
                index.to_le_bytes(),
            ]
            .concat();
            let actual = plan_closed(&request, &ctx, now).unwrap().unwrap();
            assert_eq!(actual.len(), 3);
            assert_eq!((actual[0].class, actual[0].opcode), (0, 488));
            assert_eq!(actual[0].body, activity_body(TEXT, false).unwrap());
            assert_eq!((actual[1].class, actual[1].opcode), (0, 488));
            assert_eq!(actual[1].body, activity_body(TEXT, true).unwrap());
            assert_eq!((actual[2].class, actual[2].opcode), (1, 681));
            let mut expected = vec![0, 19, 0];
            expected.extend(&request);
            expected.resize(47, 0);
            assert_eq!(actual[2].body, expected);
            assert!(actual.iter().all(|packet| !packet.compressed));
        }
        let request = [EVENT.to_le_bytes(), 1u32.to_le_bytes(), 4u32.to_le_bytes()].concat();
        ctx.actual_current_ordinary_ready = false;
        assert!(plan_closed(&request, &ctx, now).unwrap().is_none());
        ctx.actual_current_ordinary_ready = true;
        ctx.bound_account = "fixture_other";
        assert!(plan_closed(&request, &ctx, now).unwrap().is_none());
        ctx.bound_account = &row.account_id;
        ctx.actual_adventure_login_day = day - 1;
        assert!(plan_closed(&request, &ctx, now).unwrap().is_none());
        ctx.actual_adventure_login_day = day;
        let mut qualified = saved.clone();
        qualified.document.as_mut().unwrap()["Festivals"]["fixture_owner"]["Tree"]["LoginWeek"] =
            json!(3);
        ctx.document = &qualified;
        assert!(plan_closed(&request, &ctx, now).unwrap().is_none());
        let mut other = saved.clone();
        other.document.as_mut().unwrap()["Festivals"]["fixture_other"] = json!({});
        ctx.document = &other;
        assert!(plan_closed(&request, &ctx, now).unwrap().is_none());
    }
    #[test]
    fn exact_first_canonical_document_only_no_reward() {
        let doc = canonical_first("fixture_owner", 740000, (740000 - 3) / 7).unwrap();
        assert_eq!(doc["Mails"], json!([]));
        assert_eq!(doc["Festivals"]["fixture_owner"]["Tree"]["LoginAll"], 1);
        assert_eq!(doc["Festivals"]["fixture_owner"]["Tree"]["LoginWeek"], 1);
        assert_eq!(doc["Festivals"]["fixture_owner"]["Tree"]["Points"], 0);
        assert_eq!(doc["NextId"], 1);
    }
}
