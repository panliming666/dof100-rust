//! A154 fixed original ordinary negative C16 only, no admission or runtime
//! installation. Reference fd72 GameServer.GrowthDungeons.cs::EnterGrowthDungeonAsync
//! and GrowthCommandOpen; actual source-only #597 run52697647634/job163089190664.
//! No positive route, activity enrollment, quest, card, asset, or state mutation.
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::LiveActivityView,
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

const GROWTH: u32 = 400002101;
const EVENT: u16 = 2107;
const CLOSED: &str = "成长加速 · 活动当前未开启。";
const UNQUALIFIED: &str =
    "成长加速 · 达到 100 级后，在赛丽亚房间与教官百鬼对话，再到成长支援司令部的地下城大厅进入。";

/// Explicit refusal-only local profile. No positive growth or alias
/// visibility is represented by this type. Future shared schedule field
/// defaults to Unsupported in every unrelated constructor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RefusalProfile {
    #[default]
    Unsupported,
    Closed,
    EnabledUnqualified,
}

impl RefusalProfile {
    /// Input is an already validated existing operator snapshot. Demand
    /// explicit source2107 and disabled2403; source #597 disabled every
    /// other ID, including source aliases 368/851, in both actual profiles.
    pub(crate) fn from_snapshot(snapshot: &ActivitySnapshot) -> Self {
        let Some(entry) = snapshot.events.iter().find(|e| e.id == EVENT) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !snapshot.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || snapshot.events.iter().any(|e| e.enabled && e.id != EVENT)
        {
            return Self::Unsupported;
        }
        match (snapshot.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::EnabledUnqualified,
            _ => Self::Unsupported,
        }
    }
}

/// Immutable observed command scope, not eligibility. In the future shared
/// bridge the typed argument comes ONLY from the same freshly observed
/// LiveActivityView's private refusal-only field. Current raw operator
/// snapshot is trusted local input, never supplied by a client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DenialObservation {
    raw: ActivitySnapshot,
    view: LiveActivityView,
    profile: RefusalProfile,
}

impl DenialObservation {
    pub(crate) fn checked(
        raw: &str,
        view: &LiveActivityView,
        typed: RefusalProfile,
    ) -> Option<Self> {
        let raw = ActivitySnapshot::parse(raw).ok()?;
        let profile = RefusalProfile::from_snapshot(&raw);
        if view.rejected
            || raw.revision != view.schedule.revision
            || profile == RefusalProfile::Unsupported
            || profile != typed
        {
            return None;
        }
        Some(Self {
            raw,
            view: view.clone(),
            profile,
        })
    }

    /// Retaining full raw and typed live generation fences same-revision
    /// raw drift and invalid/restored transitions observed by the host.
    /// The bridge must freshly recheck owner/physical/party separately.
    pub(crate) fn same_command(&self, current: &Self) -> bool {
        self == current
    }
}

pub(crate) fn requested(request: &[u8]) -> bool {
    request.len() == 5 && request[..4] == GROWTH.to_le_bytes() && request[4] == 0
}

fn without_quest(state: &Value, key: &str) -> bool {
    match state.get(key) {
        None => true,
        Some(value) => value.as_array().is_some_and(|items| {
            items.iter().all(|v| {
                v.as_u64()
                    .is_some_and(|q| q <= u64::from(u32::MAX) && q != 8895 && q != 8896)
            })
        }),
    }
}

/// Pure packet plan only. The eventual caller must independently prove the
/// actually authenticated current endpoint and physical selected row, the
/// current ordinary no-party/no-special session, and freshly read validated
/// operator config. A packet/body or persisted record cannot assert these
/// live predicates. No generic C16 handler is replaced by this helper.
/// Dedicated read-only indexed current own view, not a synthetic global
/// snapshot. The store issues only after exact one-role and absent own
/// source registration checks. It never creates entry or reward authority.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DenialOwnerView {
    pub(crate) revision: i64,
    pub(crate) account_id: String,
    pub(crate) row: CharacterRecord,
}

pub(crate) struct DenialContext<'a> {
    pub(crate) snapshot: &'a DenialOwnerView,
    pub(crate) row: &'a CharacterRecord,
    pub(crate) runtime: &'a RoomRuntime,
    pub(crate) current_owner: bool,
    pub(crate) ordinary_solitary: bool,
    pub(crate) entry_pending: bool,
    pub(crate) observation: &'a DenialObservation,
}
pub(crate) fn plan(
    request: &[u8],
    context: &DenialContext<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let DenialContext {
        snapshot,
        row,
        runtime,
        current_owner,
        ordinary_solitary,
        entry_pending,
        observation,
    } = *context;
    if !requested(request) {
        return Ok(None);
    }
    if !current_owner
        || !ordinary_solitary
        || entry_pending
        || snapshot.revision <= 0
        || row.id == 0
        || row.account_id.is_empty()
        || snapshot.account_id != row.account_id
        || snapshot.row != *row
        || row.job != 2
        || row.level != 1
        || row.slot != 0
        || runtime.phase != "Town"
        || runtime.town != 38
        || runtime.area != 1
        || runtime.x <= 0
        || runtime.y <= 0
        || runtime.dir > 7
        || !runtime.in_login_room
        || !runtime.backpack_init_sent
        || runtime.channel_entry_area_pending
        || runtime.dungeon_id != 0
        || runtime.map_id != 0
        || runtime.player_dead
        || runtime.room_load
        || runtime.pending_room.is_some()
        || runtime.settlement_started
        || runtime.settlement_published
        || runtime.wisdom.is_some()
        || runtime.pending_story_walk.is_some()
        || runtime.active_dungeon_route.is_some()
        || runtime.siroco_chain_quest != 0
        || runtime.accepted_quests.contains(&8895)
        || runtime.accepted_quests.contains(&8896)
    {
        return Ok(None);
    }
    let state = row.state()?;
    if state.get("grow_type").and_then(Value::as_u64) != Some(1)
        || !without_quest(&state, "accepted_quests")
        || !without_quest(&state, "completed_quests")
        || state.get("blade_song").is_some()
    {
        return Ok(None);
    }
    let text = match observation.profile {
        RefusalProfile::Closed => CLOSED,
        RefusalProfile::EnabledUnqualified => UNQUALIFIED,
        RefusalProfile::Unsupported => return Ok(None),
    };
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 16,
        body: vec![0, 20, 0],
        compressed: false,
    }];
    crate::ordinary3_entry::feedback(&mut packets, text)?;
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (DenialOwnerView, CharacterRecord, RoomRuntime) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"accepted_quests":[],"completed_quests":[]})
                .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = DenialOwnerView {
            revision: 1,
            account_id: row.account_id.clone(),
            row: row.clone(),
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
        (snapshot, row, runtime)
    }
    fn config(enabled: bool) -> String {
        json!({"Revision":1,"MasterEnabled":enabled,"Events":[
            {"Id":2107,"Name":"成长加速作战","Enabled":enabled},
            {"Id":2403,"Name":"关闭其他活动","Enabled":false}
        ]})
        .to_string()
    }
    fn observation(enabled: bool) -> DenialObservation {
        let view = LiveActivityView {
            schedule: crate::journey_schedule::JourneySchedule {
                revision: 1,
                ..Default::default()
            },
            generation: 1,
            rejected: false,
        };
        DenialObservation::checked(
            &config(enabled),
            &view,
            if enabled {
                RefusalProfile::EnabledUnqualified
            } else {
                RefusalProfile::Closed
            },
        )
        .unwrap()
    }
    fn request() -> [u8; 5] {
        let mut body = [0u8; 5];
        body[..4].copy_from_slice(&GROWTH.to_le_bytes());
        body
    }
    #[test]
    fn exact_negative_original_ack_and_private_feedback_only() {
        let (snapshot, row, runtime) = fixture();
        for enabled in [false, true] {
            let packets = plan(
                &request(),
                &DenialContext {
                    snapshot: &snapshot,
                    row: &row,
                    runtime: &runtime,
                    current_owner: true,
                    ordinary_solitary: true,
                    entry_pending: false,
                    observation: &observation(enabled),
                },
            )
            .unwrap()
            .unwrap();
            assert_eq!(packets.len(), 3);
            assert_eq!(
                (
                    packets[0].class,
                    packets[0].opcode,
                    packets[0].body.as_slice()
                ),
                (1, 16, &[0, 20, 0][..])
            );
            assert_eq!(
                packets[1].body,
                crate::town_entry::activity_body(if enabled { UNQUALIFIED } else { CLOSED }, false)
                    .unwrap()
            );
            assert_eq!(
                packets[2].body,
                crate::town_entry::activity_body(if enabled { UNQUALIFIED } else { CLOSED }, true)
                    .unwrap()
            );
            assert!(
                packets[1..]
                    .iter()
                    .all(|p| p.class == 0 && p.opcode == 488 && !p.compressed)
            );
        }
        assert_eq!(snapshot.row, row);
    }
    #[test]
    fn unrelated_route_and_unsupported_actor_or_configuration_are_not_planned() {
        let (snapshot, row, runtime) = fixture();
        for (owner, solo, pending) in [
            (false, true, false),
            (true, false, false),
            (true, true, true),
        ] {
            assert!(
                plan(
                    &request(),
                    &DenialContext {
                        snapshot: &snapshot,
                        row: &row,
                        runtime: &runtime,
                        current_owner: owner,
                        ordinary_solitary: solo,
                        entry_pending: pending,
                        observation: &observation(true)
                    }
                )
                .unwrap()
                .is_none()
            );
        }
        for body in [[0u8; 5], {
            let mut b = request();
            b[4] = 1;
            b
        }] {
            assert!(
                plan(
                    &body,
                    &DenialContext {
                        snapshot: &snapshot,
                        row: &row,
                        runtime: &runtime,
                        current_owner: true,
                        ordinary_solitary: true,
                        entry_pending: false,
                        observation: &observation(true)
                    }
                )
                .unwrap()
                .is_none()
            );
        }
        let mut actor = runtime.clone();
        actor.town = 154;
        assert!(
            plan(
                &request(),
                &DenialContext {
                    snapshot: &snapshot,
                    row: &row,
                    runtime: &actor,
                    current_owner: true,
                    ordinary_solitary: true,
                    entry_pending: false,
                    observation: &observation(true)
                }
            )
            .unwrap()
            .is_none()
        );
        let mut other = snapshot.clone();
        other.account_id = "fixture_other".into();
        assert!(
            plan(
                &request(),
                &DenialContext {
                    snapshot: &other,
                    row: &row,
                    runtime: &runtime,
                    current_owner: true,
                    ordinary_solitary: true,
                    entry_pending: false,
                    observation: &observation(true)
                }
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn exact_profile_and_live_generation_reject_mixed_stale_or_invalid() {
        use crate::{journey_schedule::JourneySchedule, live_activity_schedule::visibility_body};
        // Exercise the real shared parser without publishing to a live owner.
        let inactive = visibility_body(&JourneySchedule::default()).unwrap();
        for enabled in [false, true] {
            let profile = JourneySchedule::from_shared_json(&config(enabled)).unwrap();
            let expected = if enabled {
                RefusalProfile::EnabledUnqualified
            } else {
                RefusalProfile::Closed
            };
            assert_eq!(profile.growth_refusal_profile, expected);
            assert_eq!(visibility_body(&profile).unwrap(), inactive);
        }
        let mut mixed: Value = serde_json::from_str(&config(true)).unwrap();
        mixed["Events"]
            .as_array_mut()
            .unwrap()
            .push(json!({"Id":368,"Name":"unsupported","Enabled":true}));
        let profile = JourneySchedule::from_shared_json(&mixed.to_string()).unwrap();
        assert_eq!(profile.growth_refusal_profile, RefusalProfile::Unsupported);
        assert_eq!(visibility_body(&profile).unwrap(), inactive);
        let baseline = observation(true);
        let view = &baseline.view;
        let typed = RefusalProfile::EnabledUnqualified;
        assert!(baseline.same_command(&observation(true)));
        assert!(!baseline.same_command(&observation(false)));
        let mut changed = view.clone();
        changed.generation += 2;
        let restored = DenialObservation::checked(&config(true), &changed, typed).unwrap();
        assert!(!baseline.same_command(&restored));
        changed.rejected = true;
        assert!(DenialObservation::checked(&config(true), &changed, typed).is_none());
        changed = view.clone();
        changed.schedule.revision += 1;
        assert!(DenialObservation::checked(&config(true), &changed, typed).is_none());
        assert!(DenialObservation::checked(&config(true), view, RefusalProfile::Closed).is_none());
        for enabled in [false, true] {
            let mut raw: Value = serde_json::from_str(&config(enabled)).unwrap();
            raw["Events"]
                .as_array_mut()
                .unwrap()
                .push(json!({"Id":368,"Name":"unsupported","Enabled":true}));
            let profile = if enabled {
                typed
            } else {
                RefusalProfile::Closed
            };
            assert!(DenialObservation::checked(&raw.to_string(), view, profile).is_none());
        }
        for raw in [
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2107,"Name":"growth","Enabled":true}]}),
            json!({"Revision":1,"MasterEnabled":false,"Events":[{"Id":2107,"Name":"growth","Enabled":true},{"Id":2403,"Name":"dust","Enabled":false}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2107,"Name":"growth","Enabled":true,"StartUtc":"2026-12-30T00:00:00+00:00"},{"Id":2403,"Name":"dust","Enabled":false}]}),
        ] {
            assert!(DenialObservation::checked(&raw.to_string(), view, typed).is_none());
        }
        let mut drift: Value = serde_json::from_str(&config(true)).unwrap();
        drift["Events"][0]["Name"] = json!("changed");
        let same_revision = DenialObservation::checked(&drift.to_string(), view, typed).unwrap();
        assert!(!baseline.same_command(&same_revision));
    }
}
