//! A123 detached fixed-source ordinary wrong-town refusal projection only.
//! fd72 GameServer.JewelWorkshop03.cs::HandleJewel03Async tests location
//! before ReadJewel03Async/SocketElfGemsAsync; source #605 actual A085
//! default-panel evidence. A123 optional source compile passed; actual pending.
//! No runtime registration, generic visibility, positive ring/asset or
//! activity authorization. Future private bridge must independently bind
//! actual current authenticated endpoint, successful C4/ready C1715,
//! indexed own physical snapshot and real local profile/day under locks;
//! this pure packet plan cannot mint any of those live facts.
//
//! Phase contract: actual already-ready owner at ordinary Town38/1;
//! closed + exact request -> private N488x2 then Fail19, no panel;
//! visible + exact request -> own default N1198 then same N488x2/Fail19;
//! repeat same command -> same refusal (not a once-per-day claim);
//! all phases no durable delta. Reset is actual successful C4/C7/retire
//! and observed invalid/full-generation transition, not failed C4 or a
//! client field. A085 independent C1715 default Added-only and same-active
//! revision suppression stay with its actual source-tested display path.
use crate::{
    activity_control::ActivitySnapshot,
    jewel_default_panel::DefaultJewelPanel,
    live_activity_schedule::LiveActivityView,
    room_loading::RoomRuntime,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

const SOURCE_EVENT: u16 = 4181;
const WORKSHOP: u32 = 4179;
const MASK: u32 = 7;
// Original fd72 ElfActivities.Pvf.cs::Gems, refusal-only absence.
const GEMS: [i64; 7] = [
    490025758, 490025741, 490025742, 490025743, 490025744, 490025745, 490025746,
];
const WRONG_TOWN: &str = "精灵宝戒 · 本次未扣宝石，请到精灵村佩雅诺身边";

/// Explicit local source default profiles only. Does not represent any
/// generic activity visibility, alias permission or positive craft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum JewelRefusalProfile {
    #[default]
    Unsupported,
    Closed,
    Visible,
}
impl JewelRefusalProfile {
    pub(crate) fn from_snapshot(raw: &ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == SOURCE_EVENT) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != SOURCE_EVENT)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Visible,
            _ => Self::Unsupported,
        }
    }
}

/// Private immutable observation, input only from already validated local
/// operator metadata; typed profile must eventually be the matching
/// dedicated field on the freshly observed LiveActivityView. This pure
/// type is not proof of an actual authorized owner or source ready phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct JewelRefusalObservation {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    profile: JewelRefusalProfile,
}
impl JewelRefusalObservation {
    pub(crate) fn checked(
        raw: &str,
        live: &LiveActivityView,
        typed: JewelRefusalProfile,
    ) -> Option<Self> {
        let parsed_schedule =
            crate::journey_schedule::JourneySchedule::from_shared_json(raw).ok()?;
        let raw = ActivitySnapshot::parse(raw).ok()?;
        let profile = JewelRefusalProfile::from_snapshot(&raw);
        if live.rejected
            || parsed_schedule != live.schedule
            || raw.revision != live.schedule.revision
            || profile == JewelRefusalProfile::Unsupported
            || profile != typed
        {
            return None;
        }
        Some(Self {
            raw,
            live: live.clone(),
            profile,
        })
    }
    pub(crate) fn same_command(&self, current: &Self) -> bool {
        self == current
    }
}

pub(crate) fn exact_request(body: &[u8]) -> bool {
    body.len() == 8 && body[..4] == WORKSHOP.to_le_bytes() && body[4..] == MASK.to_le_bytes()
}

// Conservatively reject malformed or any raw gem mention; source
// GetInventory's effective held rows additionally must have none. This
// is never an acquisition/custody/consumption implementation.
fn no_held_gems(state: &Value, now: i64) -> bool {
    let well_formed = match state.get("inventory") {
        None | Some(Value::Null) => true,
        Some(Value::Array(rows)) => rows.iter().all(|raw| {
            let Some(raw) = raw.as_array().filter(|raw| raw.len() >= 3) else {
                return false;
            };
            raw[0]
                .as_i64()
                .is_some_and(|slot| (0..=i64::from(i32::MAX)).contains(&slot))
                && raw[1]
                    .as_i64()
                    .is_some_and(|item| item > 0 && !GEMS.contains(&item))
                && raw[2].as_i64().is_some_and(|count| count > 0)
        }),
        _ => false,
    };
    well_formed
        && crate::period_inventory::effective_inventory(state, now)
            .iter()
            .all(|(_, item, count)| *count <= 0 || !GEMS.contains(item))
}

fn ordinary_wrong_town(runtime: &RoomRuntime) -> bool {
    runtime.phase == "Town"
        && runtime.town == 38
        && runtime.area == 1
        && runtime.x > 0
        && runtime.y > 0
        && runtime.dir <= 7
        && runtime.in_login_room
        && runtime.backpack_init_sent
        && !runtime.channel_entry_area_pending
        && runtime.dungeon_id == 0
        && runtime.map_id == 0
        && !runtime.player_dead
        && !runtime.room_load
        && runtime.pending_room.is_none()
        && !runtime.settlement_started
        && !runtime.settlement_published
        && runtime.wisdom.is_none()
        && runtime.pending_story_walk.is_none()
        && runtime.active_dungeon_route.is_none()
        && runtime.siroco_chain_quest == 0
}

pub(crate) struct JewelRefusalContext<'a> {
    pub(crate) snapshot: &'a NativeAccountSnapshot,
    pub(crate) physical: &'a CharacterRecord,
    pub(crate) saved: &'a JourneyDocument,
    pub(crate) runtime: &'a RoomRuntime,
    /// Actual trusted host seconds only in the future real bridge, never
    /// a client input. Tests only exercise a detached static projection.
    pub(crate) now: i64,
    pub(crate) observation: &'a JewelRefusalObservation,
}

/// Pure immutable packet planning for exactly one source denial. The
/// caller MUST additionally prove actual current endpoint/party/ready
/// selection and fresh indexed persisted owner and validate full current
/// profile/day again before send. No actual route or send here, and no
/// generic fallback for unsupported requests.
pub(crate) fn plan_exact_refusal(
    body: &[u8],
    ctx: &JewelRefusalContext<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !exact_request(body)
        || !ordinary_wrong_town(ctx.runtime)
        || ctx.snapshot.revision <= 0
        || ctx.physical.slot != 0
        || ctx.now < 0
        || crate::journey::service_day(ctx.now).is_err()
    {
        return Ok(None);
    }
    let Some(default) = DefaultJewelPanel::from_current(ctx.snapshot, ctx.physical, ctx.saved)
    else {
        return Ok(None);
    };
    let state = ctx.physical.state()?;
    if !no_held_gems(&state, ctx.now) {
        return Ok(None);
    }
    let mut packets = Vec::new();
    match ctx.observation.profile {
        JewelRefusalProfile::Unsupported => return Ok(None),
        JewelRefusalProfile::Closed => {}
        JewelRefusalProfile::Visible => packets.push(EntryPacket {
            class: 0,
            opcode: 1198,
            body: default.body().to_vec(),
            compressed: false,
        }),
    }
    crate::ordinary3_entry::feedback(&mut packets, WRONG_TOWN)?;
    let mut ack = vec![0; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..11].copy_from_slice(body);
    packets.push(EntryPacket {
        class: 1,
        opcode: 681,
        body: ack,
        compressed: false,
    });
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, store::AccountRecord};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    fn fixture() -> (
        NativeAccountSnapshot,
        CharacterRecord,
        JourneyDocument,
        RoomRuntime,
    ) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_jewel_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let saved = JourneyDocument {
            revision: 0,
            document: None,
        };
        let runtime = RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 1,
            x: 450,
            y: 234,
            dir: 5,
            in_login_room: true,
            backpack_init_sent: true,
            ..Default::default()
        };
        (snapshot, row, saved, runtime)
    }
    fn raw(visible: bool) -> String {
        json!({"Revision":1,"MasterEnabled":visible,"Events":[
            {"Id":4181,"Name":"Jewel","Enabled":visible},
            {"Id":2403,"Name":"Dust","Enabled":false}
        ]})
        .to_string()
    }
    fn view(raw: &str) -> LiveActivityView {
        LiveActivityView {
            schedule: JourneySchedule::from_shared_json(raw).unwrap(),
            generation: 1,
            rejected: false,
        }
    }
    fn observation(visible: bool) -> JewelRefusalObservation {
        let raw = raw(visible);
        let view = view(&raw);
        JewelRefusalObservation::checked(
            &raw,
            &view,
            if visible {
                JewelRefusalProfile::Visible
            } else {
                JewelRefusalProfile::Closed
            },
        )
        .unwrap()
    }
    fn request() -> [u8; 8] {
        let mut body = [0u8; 8];
        body[..4].copy_from_slice(&WORKSHOP.to_le_bytes());
        body[4..].copy_from_slice(&MASK.to_le_bytes());
        body
    }
    const NOW: i64 = 1_700_000_000;
    fn ctx<'a>(
        snapshot: &'a NativeAccountSnapshot,
        physical: &'a CharacterRecord,
        saved: &'a JourneyDocument,
        runtime: &'a RoomRuntime,
        observation: &'a JewelRefusalObservation,
    ) -> JewelRefusalContext<'a> {
        JewelRefusalContext {
            snapshot,
            physical,
            saved,
            runtime,
            now: NOW,
            observation,
        }
    }
    fn digest(body: &[u8]) -> String {
        format!("{:x}", Sha256::digest(body))
    }
    #[test]
    fn exact_default_and_fixed_wrong_town_packet_order_no_write() {
        let (snapshot, row, saved, runtime) = fixture();
        let prior = saved.clone();
        let body = request();
        for visible in [false, true] {
            let observation = observation(visible);
            let context = ctx(&snapshot, &row, &saved, &runtime, &observation);
            let first = plan_exact_refusal(&body, &context).unwrap().unwrap();
            let repeat = plan_exact_refusal(&body, &context).unwrap().unwrap();
            let expected = if visible {
                vec![(0, 1198), (0, 488), (0, 488), (1, 681)]
            } else {
                vec![(0, 488), (0, 488), (1, 681)]
            };
            assert_eq!(
                first
                    .iter()
                    .map(|p| (p.class, p.opcode))
                    .collect::<Vec<_>>(),
                expected
            );
            assert!(first.iter().zip(&repeat).all(|(a, b)| a.class == b.class
                && a.opcode == b.opcode
                && a.body == b.body
                && !a.compressed
                && !b.compressed));
            let n = usize::from(visible);
            if visible {
                let mut panel = [0u8; 37];
                panel[..4].copy_from_slice(&WORKSHOP.to_le_bytes());
                assert_eq!(first[0].body, panel);
            }
            // Independent source literal CP54936-derived body hashes, not
            // a claim that actual source wrong-town receipt ran already.
            assert_eq!(
                digest(&first[n].body),
                "3d03c10aff8645b468df814aa81a2867f25612d61bfcf5268ab0c787710475ff"
            );
            assert_eq!(
                digest(&first[n + 1].body),
                "a5a846ce475b412dfb73a4c68bb63829bfdc9aec4c72bc5c8170f3ac83d05829"
            );
            let mut ack = vec![0; 47];
            ack[1..3].copy_from_slice(&19u16.to_le_bytes());
            ack[3..11].copy_from_slice(&body);
            assert_eq!(first[n + 2].body, ack);
        }
        assert_eq!(saved, prior);
    }
    #[test]
    fn rejects_other_request_owner_location_assets_and_stale_ready() {
        let (snapshot, row, saved, runtime) = fixture();
        let observation = observation(true);
        let body = request();
        for wrong in [
            vec![],
            [WORKSHOP.to_le_bytes(), 0u32.to_le_bytes()].concat(),
            [WORKSHOP.to_le_bytes(), 11u32.to_le_bytes()].concat(),
            [4181u32.to_le_bytes(), MASK.to_le_bytes()].concat(),
        ] {
            assert!(
                plan_exact_refusal(
                    &wrong,
                    &ctx(&snapshot, &row, &saved, &runtime, &observation)
                )
                .unwrap()
                .is_none()
            );
        }
        for wrong in [
            RoomRuntime {
                town: 156,
                ..runtime.clone()
            },
            RoomRuntime {
                backpack_init_sent: false,
                ..runtime.clone()
            },
            RoomRuntime {
                dungeon_id: 1,
                ..runtime.clone()
            },
            RoomRuntime {
                channel_entry_area_pending: true,
                ..runtime.clone()
            },
        ] {
            assert!(
                plan_exact_refusal(&body, &ctx(&snapshot, &row, &saved, &wrong, &observation))
                    .unwrap()
                    .is_none()
            );
        }
        let mut wrong = row.clone();
        wrong.account_id = "fixture_other".into();
        assert!(
            plan_exact_refusal(
                &body,
                &ctx(&snapshot, &wrong, &saved, &runtime, &observation)
            )
            .unwrap()
            .is_none()
        );
        for inventory in [
            json!([[11, GEMS[0], 1]]),
            json!({"invalid":1}),
            json!([["invalid", GEMS[1], 1]]),
            json!([[-1, 1106, 1]]),
            json!([[2147483648i64, 1106, 1]]),
            json!([[11, 1106, -1]]),
            json!([[11, 1106, 0]]),
        ] {
            let mut wrong = row.clone();
            wrong.state_json = json!({"grow_type":1,"inventory":inventory}).to_string();
            let mut physical = snapshot.clone();
            physical.characters = vec![wrong.clone()];
            assert!(
                plan_exact_refusal(
                    &body,
                    &ctx(&physical, &wrong, &saved, &runtime, &observation)
                )
                .unwrap()
                .is_none()
            );
        }
        for book in [
            json!({"ActiveRing":{}}),
            json!({"FoundSets":1}),
            json!({"FoundSets":"0"}),
        ] {
            let mut doc = json!({"Festivals":{}});
            doc["Festivals"][&row.account_id] = book;
            let malformed = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            assert!(
                plan_exact_refusal(
                    &body,
                    &ctx(&snapshot, &row, &malformed, &runtime, &observation)
                )
                .unwrap()
                .is_none()
            );
        }
    }
    #[test]
    fn checked_profiles_have_no_generic_visibility_or_stale_generation() {
        use crate::live_activity_schedule::visibility_body;
        let active = raw(true);
        let baseline = observation(true);
        let closed = raw(false);
        assert_eq!(
            visibility_body(&view(&active).schedule).unwrap(),
            visibility_body(&view(&closed).schedule).unwrap()
        );
        assert!(baseline.same_command(&observation(true)));
        assert!(!baseline.same_command(&observation(false)));
        let mut live = view(&active);
        live.generation += 1;
        let restored =
            JewelRefusalObservation::checked(&active, &live, JewelRefusalProfile::Visible).unwrap();
        assert!(!baseline.same_command(&restored));
        let mut mismatched = view(&active);
        mismatched.schedule.classic_enabled = true;
        assert!(
            JewelRefusalObservation::checked(&active, &mismatched, JewelRefusalProfile::Visible)
                .is_none()
        );
        live.rejected = true;
        assert!(
            JewelRefusalObservation::checked(&active, &live, JewelRefusalProfile::Visible)
                .is_none()
        );
        let mut changed: Value = serde_json::from_str(&active).unwrap();
        changed["Events"][0]["Name"] = json!("changed");
        let drift = JewelRefusalObservation::checked(
            &changed.to_string(),
            &view(&active),
            JewelRefusalProfile::Visible,
        )
        .unwrap();
        assert!(!baseline.same_command(&drift));
        for raw in [
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":4181,"Name":"Jewel","Enabled":true}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":4181,"Name":"Jewel","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":true}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":4181,"Name":"Jewel","Enabled":true},{"Id":4179,"Name":"Alias","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":false}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":4181,"Name":"Jewel","Enabled":true,"StartUtc":"2026-01-01T00:00:00Z"},{"Id":2403,"Name":"Dust","Enabled":false}]}),
        ] {
            assert!(
                JewelRefusalObservation::checked(
                    &raw.to_string(),
                    &view(&active),
                    JewelRefusalProfile::Visible
                )
                .is_none()
            );
        }
    }
}
