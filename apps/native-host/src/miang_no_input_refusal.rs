//! Detached F212 / F213–217 source-defined no-input refusal projection.
//! fd72 GameServer.Miang.cs and CharStore.Miang.cs. Source oracles are
//! compile-reviewed only at this point, not actual source/native parity.
//! No general visibility, asset/funding/entry,
//! session mutation or RNG. A future private bridge must prove actual
//! authenticated same endpoint, completed selection/ready C1715, fresh
//! indexed owner snapshot, no placed preview/funding/run and immutable
//! current raw+typed profile/day under existing command binding. The
//! current native host has no Miang preview/run implementation; this pure
//! helper is not a constructor for that or an entitlement to add one.
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::LiveActivityView,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

const EVENT: u16 = 2535;
const CLOSED_NOTICE: &str = "云上长安战未央当前未开启，未消耗物品。";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MiangRefusalProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl MiangRefusalProfile {
    pub(crate) fn from_snapshot(raw: &ActivitySnapshot) -> Self {
        let Some(event) = raw.events.iter().find(|e| e.id == EVENT) else {
            return Self::Unsupported;
        };
        if event.start_utc.is_some()
            || event.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != EVENT)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, event.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct MiangRefusalObservation {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    profile: MiangRefusalProfile,
}
impl MiangRefusalObservation {
    pub(crate) fn checked(raw: &str, live: &LiveActivityView) -> Option<Self> {
        let schedule = crate::journey_schedule::JourneySchedule::from_shared_json(raw).ok()?;
        let raw = ActivitySnapshot::parse(raw).ok()?;
        if live.rejected || schedule != live.schedule || raw.revision != live.schedule.revision {
            return None;
        }
        let profile = MiangRefusalProfile::from_snapshot(&raw);
        if profile == MiangRefusalProfile::Unsupported
            || profile != live.schedule.miang_refusal_profile
        {
            return None;
        }
        Some(Self {
            raw,
            live: live.clone(),
            profile,
        })
    }
    pub(crate) fn is_closed(&self) -> bool {
        self.profile == MiangRefusalProfile::Closed
    }
    pub(crate) fn same_command(&self, fresh: &Self) -> bool {
        self == fresh
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Refusal {
    Preview(u8),
    Craft,
    NoPlacement,
}
// Only the exact direct payloads exercised by the detached source tests.
// No parsing of broader modes, ids, slots, price or embedded prefix.
fn request(op: u16, body: &[u8]) -> Option<Refusal> {
    match op {
        1782 if body.len() == 5 && body[0] <= 2 && body[1..] == [0; 4] => {
            Some(Refusal::Preview(body[0]))
        }
        1783 if body
            == [
                &[0][..],
                &0i32.to_le_bytes(),
                &0i32.to_le_bytes(),
                &1i32.to_le_bytes(),
                &0i32.to_le_bytes(),
                &0i32.to_le_bytes(),
            ]
            .concat() =>
        {
            Some(Refusal::Craft)
        }
        1784 | 1823 if body == [0; 12] => Some(Refusal::Craft),
        1822 if body
            == (0i32..4)
                .flat_map(|slot| [slot.to_le_bytes(), 0i32.to_le_bytes()].concat())
                .collect::<Vec<_>>() =>
        {
            Some(Refusal::Craft)
        }
        1891 if body == [0; 4] => Some(Refusal::NoPlacement),
        _ => None,
    }
}

pub(crate) fn exact_request(op: u16, body: &[u8]) -> bool {
    request(op, body).is_some()
}

fn empty_inputs(state: &Value) -> bool {
    state.is_object()
        && ["jade_inventory", "miang_compasses"]
            .iter()
            .all(|field| match state.get(*field) {
                None | Some(Value::Null) => true,
                Some(Value::Array(rows)) => rows.is_empty(),
                _ => false,
            })
}
fn exact_town(runtime: &RoomRuntime) -> bool {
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
pub(crate) struct MiangRefusalContext<'a> {
    pub(crate) snapshot: &'a NativeAccountSnapshot,
    pub(crate) physical: &'a CharacterRecord,
    pub(crate) runtime: &'a RoomRuntime,
    pub(crate) now: i64,
    pub(crate) observation: &'a MiangRefusalObservation,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
// Never send here; no session preview or run can be created or cleared.
// Empty-remove ACK is only a no-op projection when the future bridge
// has independently proven an already-empty actual preview.
pub(crate) fn plan_exact_refusal(
    op: u16,
    body: &[u8],
    ctx: &MiangRefusalContext<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let Some(req) = request(op, body) else {
        return Ok(None);
    };
    let row = ctx.physical;
    if !exact_town(ctx.runtime)
        || ctx.snapshot.revision <= 0
        || row.id == 0
        || row.account_id.is_empty()
        || ctx.snapshot.account.id != row.account_id
        || ctx.snapshot.characters.as_slice() != std::slice::from_ref(row)
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || ctx.now < 0
        || !crate::journey::service_day(ctx.now).is_ok_and(|day| day > 0)
    {
        return Ok(None);
    }
    let state = row.state()?;
    if state.get("grow_type").and_then(Value::as_u64) != Some(1) || !empty_inputs(&state) {
        return Ok(None);
    }
    let closed = ctx.observation.profile == MiangRefusalProfile::Closed;
    let remove = req == Refusal::Preview(1);
    let mut packets = Vec::new();
    if remove || closed && matches!(req, Refusal::Preview(_) | Refusal::NoPlacement) {
        packets.push(packet(0, 1927, vec![1]));
    }
    let ack = match req {
        Refusal::Preview(action) => {
            let result = if remove { 0u32 } else { 4 };
            [
                &[1][..],
                &result.to_le_bytes(),
                &[action],
                &0i32.to_le_bytes(),
            ]
            .concat()
        }
        Refusal::Craft => [&[1][..], &4u32.to_le_bytes(), &(-1i32).to_le_bytes()].concat(),
        Refusal::NoPlacement => vec![0, 19, 0],
    };
    packets.push(packet(1, op, ack));
    if closed && !remove {
        crate::ordinary3_entry::feedback(&mut packets, CLOSED_NOTICE)?;
    }
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, store::AccountRecord};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    fn raw(active: bool) -> String {
        json!({"Revision":1,"MasterEnabled":active,"Events":[{"Id":2535,"Name":"Miang","Enabled":active},{"Id":2403,"Name":"Dust","Enabled":false}]}).to_string()
    }
    fn view(raw: &str) -> LiveActivityView {
        LiveActivityView {
            schedule: JourneySchedule::from_shared_json(raw).unwrap(),
            generation: 1,
            rejected: false,
        }
    }
    fn observed(active: bool) -> MiangRefusalObservation {
        let raw = raw(active);
        MiangRefusalObservation::checked(&raw, &view(&raw)).unwrap()
    }
    fn fixture() -> (NativeAccountSnapshot, CharacterRecord, RoomRuntime) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_miang_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"jade_inventory":[],"miang_compasses":[]}).to_string(),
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
    fn context<'a>(
        snapshot: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        runtime: &'a RoomRuntime,
        observation: &'a MiangRefusalObservation,
    ) -> MiangRefusalContext<'a> {
        MiangRefusalContext {
            snapshot,
            physical: row,
            runtime,
            now: 1_700_000_000,
            observation,
        }
    }
    fn digest(body: &[u8]) -> String {
        format!("{:x}", Sha256::digest(body))
    }
    #[test]
    fn exact_source_no_input_refusal_packet_order_and_bodies() {
        let (snapshot, row, runtime) = fixture();
        let cases = [
            (1782, vec![0; 5]),
            (1782, vec![1, 0, 0, 0, 0]),
            (1782, vec![2, 0, 0, 0, 0]),
            (
                1783,
                vec![
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ],
            ),
            (1784, vec![0; 12]),
            (
                1822,
                vec![
                    0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3, 0,
                    0, 0, 0, 0, 0, 0,
                ],
            ),
            (1823, vec![0; 12]),
            (1891, vec![0; 4]),
        ];
        for active in [false, true] {
            let observation = observed(active);
            let ctx = context(&snapshot, &row, &runtime, &observation);
            for (op, body) in &cases {
                let packets = plan_exact_refusal(*op, body, &ctx).unwrap().unwrap();
                let remove = *op == 1782 && body[0] == 1;
                let empty = remove || !active && matches!(*op, 1782 | 1891);
                let mut expected = Vec::new();
                if empty {
                    expected.push((0, 1927, vec![1]));
                }
                let ack = match *op {
                    1782 => vec![1, if remove { 0 } else { 4 }, 0, 0, 0, body[0], 0, 0, 0, 0],
                    1891 => vec![0, 19, 0],
                    _ => vec![1, 4, 0, 0, 0, 255, 255, 255, 255],
                };
                expected.push((1, *op, ack));
                assert_eq!(
                    packets.len(),
                    expected.len() + if !active && !remove { 2 } else { 0 }
                );
                for (actual, (class, opcode, body)) in packets.iter().zip(&expected) {
                    assert_eq!(
                        (actual.class, actual.opcode, &actual.body, actual.compressed),
                        (*class, *opcode, body, false)
                    );
                }
                if !active && !remove {
                    let feedback = &packets[expected.len()..];
                    assert!(feedback.iter().all(|p| p.class == 0
                        && p.opcode == 488
                        && !p.compressed
                        && p.body.len() == 43));
                    assert_eq!(
                        digest(&feedback[0].body),
                        "ae3aa1116d5ffe85b82b9f67e4d50e71bbe2b8f3fbc713206311a493caf2d64a"
                    );
                    assert_eq!(
                        digest(&feedback[1].body),
                        "86ecdbe5d1e18e532f18fad6ef33951c599d529b74687b20e4a573abc5f1be38"
                    );
                }
            }
        }
        assert_eq!(snapshot.characters.as_slice(), std::slice::from_ref(&row));
    }
    #[test]
    fn unsupported_requests_assets_owner_and_runtime_fail_closed() {
        let (mut snapshot, row, mut runtime) = fixture();
        let observation = observed(true);
        let c = context(&snapshot, &row, &runtime, &observation);
        for (op, body) in [
            (1782, vec![0, 1, 0, 0, 0]),
            (1782, vec![3, 0, 0, 0, 0]),
            (1783, vec![0; 21]),
            (1822, vec![0; 32]),
            (1891, vec![1, 0, 0, 0]),
            (26, vec![0; 12]),
            (1784, vec![0; 25]),
        ] {
            assert!(plan_exact_refusal(op, &body, &c).unwrap().is_none());
        }
        for state in [
            json!({"grow_type":1,"miang_compasses":[{}]}),
            json!({"grow_type":1,"jade_inventory":[{}]}),
            json!({"grow_type":1,"jade_inventory":{}}),
            json!({"grow_type":1,"miang_compasses":"[]"}),
        ] {
            let mut other = row.clone();
            other.state_json = state.to_string();
            snapshot.characters = vec![other.clone()];
            assert!(
                plan_exact_refusal(
                    1891,
                    &[0; 4],
                    &context(&snapshot, &other, &runtime, &observation)
                )
                .unwrap()
                .is_none()
            );
        }
        snapshot.characters = vec![row.clone()];
        snapshot.account.id = "foreign".into();
        assert!(
            plan_exact_refusal(
                1782,
                &[0; 5],
                &context(&snapshot, &row, &runtime, &observation)
            )
            .unwrap()
            .is_none()
        );
        snapshot.account.id = row.account_id.clone();
        runtime.backpack_init_sent = false;
        assert!(
            plan_exact_refusal(
                1782,
                &[0; 5],
                &context(&snapshot, &row, &runtime, &observation)
            )
            .unwrap()
            .is_none()
        );
        runtime.backpack_init_sent = true;
        runtime.dungeon_id = 1000;
        assert!(
            plan_exact_refusal(
                1782,
                &[0; 5],
                &context(&snapshot, &row, &runtime, &observation)
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn exact_profile_observation_generation_and_mixed_refusal() {
        let text = raw(true);
        let current = view(&text);
        let prior = MiangRefusalObservation::checked(&text, &current).unwrap();
        let mut wrong_typed = current.clone();
        wrong_typed.schedule.miang_refusal_profile = MiangRefusalProfile::Closed;
        assert!(MiangRefusalObservation::checked(&text, &wrong_typed).is_none());
        let mut changed = current.clone();
        changed.generation += 1;
        assert!(!prior.same_command(&MiangRefusalObservation::checked(&text, &changed).unwrap()));
        changed.rejected = true;
        assert!(MiangRefusalObservation::checked(&text, &changed).is_none());
        for invalid in [
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2535,"Name":"Miang","Enabled":true}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2535,"Name":"Miang","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":true}]}),
            json!({"Revision":1,"MasterEnabled":false,"Events":[{"Id":2535,"Name":"Miang","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":false}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2535,"Name":"Miang","Enabled":true,"StartUtc":"2020-01-01T00:00:00Z"},{"Id":2403,"Name":"Dust","Enabled":false}]}),
            json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2535,"Name":"Miang","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":false},{"Id":2636,"Name":"Classic","Enabled":true}]}),
        ] {
            let invalid = invalid.to_string();
            assert!(MiangRefusalObservation::checked(&invalid, &view(&invalid)).is_none());
        }
    }
}
