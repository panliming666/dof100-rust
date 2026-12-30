//! Detached A078 exact current-owner missing-transformer refusal projection.
//! fd72 EpicChoiceCN.cs ChooseDanjinEpicAsync. No catalogue transformation,
//! asset placement, ticket creation, debit, consumption, RNG, or admission.
//! The known output is only the exact already-source-tested refusal request.
//! Actual original/native source receipt remains mandatory before registration.
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::LiveActivityView,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

const EVENT: u16 = 2636;
const NOTICE: &str =
    "请在土罐商店开放时回到普通城镇，选择背包中的装备和变换器。 原装备和变换器已保留。";
const OUTPUT: u32 = 100100843;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EpicChoiceRefusalProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl EpicChoiceRefusalProfile {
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
pub(crate) struct EpicChoiceRefusalObservation {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    profile: EpicChoiceRefusalProfile,
}
impl EpicChoiceRefusalObservation {
    pub(crate) fn checked(raw: &str, live: &LiveActivityView) -> Option<Self> {
        let schedule = crate::journey_schedule::JourneySchedule::from_shared_json(raw).ok()?;
        let raw = ActivitySnapshot::parse(raw).ok()?;
        if live.rejected || schedule != live.schedule || raw.revision != live.schedule.revision {
            return None;
        }
        let profile = EpicChoiceRefusalProfile::from_snapshot(&raw);
        if profile == EpicChoiceRefusalProfile::Unsupported
            || live.schedule.classic_enabled != (profile == EpicChoiceRefusalProfile::Active)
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
        self.profile == EpicChoiceRefusalProfile::Closed
    }
    pub(crate) fn same_command(&self, fresh: &Self) -> bool {
        self == fresh
    }
}

// Only exact ordinary no-ticket test request; no wider slot/parser admission.
fn request(body: &[u8]) -> Option<[u16; 2]> {
    if body.len() != 9 || body[0] != 0 || u32::from_le_bytes(body[5..9].try_into().ok()?) != OUTPUT
    {
        return None;
    }
    let a = u16::from_le_bytes(body[1..3].try_into().ok()?);
    let b = u16::from_le_bytes(body[3..5].try_into().ok()?);
    (a >= 1 && a < b && b <= 128).then_some([a, b])
}
pub(crate) fn exact_request(op: u16, body: &[u8]) -> bool {
    op == 1937 && request(body).is_some()
}

fn empty_positions(state: &Value, now: i64) -> Option<[u16; 2]> {
    if !state.is_object() || now < 0 {
        return None;
    }
    let mut raw = std::collections::BTreeSet::new();
    match state.get("inventory") {
        None | Some(Value::Null) => {}
        Some(Value::Array(rows)) => {
            if rows.len() > u16::MAX as usize {
                return None;
            }
            for item in rows {
                let fields = item.as_array()?;
                if fields.len() < 3 {
                    return None;
                }
                let slot = u16::try_from(fields[0].as_u64()?).ok()?;
                let id = fields[1].as_i64()?;
                let count = fields[2].as_i64()?;
                if id <= 0 || count <= 0 || matches!(id, 490026070 | 490026071) || !raw.insert(slot)
                {
                    return None;
                }
            }
        }
        _ => return None,
    }
    let mut used = std::collections::BTreeSet::new();
    for (slot, id, count) in crate::period_inventory::effective_inventory(state, now) {
        if id <= 0
            || count <= 0
            || matches!(id, 490026070 | 490026071)
            || !used.insert(u16::try_from(slot).ok()?)
        {
            return None;
        }
    }
    let slots: Vec<u16> = (1..=128).filter(|s| !used.contains(s)).take(2).collect();
    if slots.iter().any(|s| raw.contains(s)) {
        return None;
    }
    slots.try_into().ok()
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
pub(crate) struct EpicChoiceRefusalContext<'a> {
    pub(crate) snapshot: &'a NativeAccountSnapshot,
    pub(crate) physical: &'a CharacterRecord,
    pub(crate) runtime: &'a RoomRuntime,
    pub(crate) now: i64,
    pub(crate) observation: &'a EpicChoiceRefusalObservation,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
// Pure projection. No call to any source transform or RNG is possible.
pub(crate) fn plan_exact_refusal(
    op: u16,
    body: &[u8],
    ctx: &EpicChoiceRefusalContext<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if op != 1937 {
        return Ok(None);
    }
    let Some(slots) = request(body) else {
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
        || ctx.observation.profile == EpicChoiceRefusalProfile::Unsupported
    {
        return Ok(None);
    }
    let state = row.state()?;
    if state.get("grow_type").and_then(Value::as_u64) != Some(1)
        || empty_positions(&state, ctx.now) != Some(slots)
    {
        return Ok(None);
    }
    let mut ack = vec![0; 12];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&19i32.to_le_bytes());
    let mut packets = vec![packet(1, 1937, ack)];
    crate::ordinary3_entry::feedback(&mut packets, NOTICE)?;
    Ok(Some(packets))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, store::AccountRecord};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    fn raw(active: bool) -> String {
        json!({"Revision":1,"MasterEnabled":active,"Events":[{"Id":2636,"Name":"EpicChoice","Enabled":active},{"Id":2403,"Name":"Dust","Enabled":false}]}).to_string()
    }
    fn view(raw: &str) -> LiveActivityView {
        LiveActivityView {
            schedule: JourneySchedule::from_shared_json(raw).unwrap(),
            generation: 1,
            rejected: false,
        }
    }
    fn observed(active: bool) -> EpicChoiceRefusalObservation {
        let raw = raw(active);
        EpicChoiceRefusalObservation::checked(&raw, &view(&raw)).unwrap()
    }
    fn fixture() -> (NativeAccountSnapshot, CharacterRecord, RoomRuntime) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_epic_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"inventory":[[1,1,100]]}).to_string(),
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
        observation: &'a EpicChoiceRefusalObservation,
    ) -> EpicChoiceRefusalContext<'a> {
        EpicChoiceRefusalContext {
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
    fn body(slots: [u16; 2]) -> [u8; 9] {
        let mut data = [0; 9];
        data[1..3].copy_from_slice(&slots[0].to_le_bytes());
        data[3..5].copy_from_slice(&slots[1].to_le_bytes());
        data[5..9].copy_from_slice(&OUTPUT.to_le_bytes());
        data
    }
    #[test]
    fn exact_source_missing_transformer_refusal_packet_order() {
        let (snapshot, row, runtime) = fixture();
        let state = row.state().unwrap();
        let slots = empty_positions(&state, 1_700_000_000).unwrap();
        for active in [false, true] {
            let observed = observed(active);
            let ctx = context(&snapshot, &row, &runtime, &observed);
            let packets = plan_exact_refusal(1937, &body(slots), &ctx)
                .unwrap()
                .unwrap();
            assert_eq!(packets.len(), 3);
            assert_eq!(
                (
                    packets[0].class,
                    packets[0].opcode,
                    packets[0].body.as_slice(),
                    packets[0].compressed
                ),
                (1, 1937, &[1, 19, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], false)
            );
            for (i, kind) in [(1, 2), (2, 3)] {
                let p = &packets[i];
                assert_eq!(
                    (p.class, p.opcode, p.compressed, p.body[0]),
                    (0, 488, false, kind)
                );
                assert!(
                    p.body.len() > 5
                        && u32::from_le_bytes(p.body[1..5].try_into().unwrap()) as usize
                            == p.body.len() - 5
                );
            }
            assert_eq!(&packets[1].body[1..], &packets[2].body[1..]);
            assert_eq!(packets[1].body.len(), 86);
            assert_eq!(
                digest(&packets[1].body),
                "9ab3677fd89160b27930ca4cb8aab1a6b19d2908595fe63287c8e444aa3c8742"
            );
            assert_eq!(
                digest(&packets[2].body),
                "19b254d10e66ca77cf23081ef46b05a3a12095bd5585da4cb88adb8bdbd7cb0f"
            );
        }
        assert_eq!(snapshot.characters.as_slice(), std::slice::from_ref(&row));
    }
    #[test]
    fn unsupported_requests_held_assets_owner_runtime_and_profile_fail_closed() {
        let (mut snapshot, row, mut runtime) = fixture();
        let obs = observed(true);
        let slots = empty_positions(&row.state().unwrap(), 1_700_000_000).unwrap();
        for bad in [
            body([0, slots[1]]),
            body([slots[0], slots[0]]),
            body([127, 128]),
        ] {
            assert!(
                plan_exact_refusal(1937, &bad, &context(&snapshot, &row, &runtime, &obs))
                    .unwrap()
                    .is_none()
            );
        }
        let mut wrong = body(slots);
        wrong[5] ^= 1;
        let mut mode = body(slots);
        mode[0] = 1;
        for bad in [&wrong[..], &mode[..], &body(slots)[..8]] {
            assert!(
                plan_exact_refusal(1937, bad, &context(&snapshot, &row, &runtime, &obs))
                    .unwrap()
                    .is_none()
            );
        }
        assert!(
            plan_exact_refusal(
                1938,
                &body(slots),
                &context(&snapshot, &row, &runtime, &obs)
            )
            .unwrap()
            .is_none()
        );
        for state in [
            json!({"grow_type":1,"inventory":[[1,1,100],[3,490026070,1]]}),
            json!({"grow_type":1,"inventory":[[1,1,100],[3,490026071,1]]}),
            json!({"grow_type":1,"inventory":[[1,1,100],[1,2,1]]}),
            json!({"grow_type":1,"inventory":{}}),
            json!({"grow_type":2,"inventory":[]}),
        ] {
            let mut other = row.clone();
            other.state_json = state.to_string();
            snapshot.characters = vec![other.clone()];
            assert!(
                plan_exact_refusal(
                    1937,
                    &body(slots),
                    &context(&snapshot, &other, &runtime, &obs)
                )
                .unwrap()
                .is_none()
            );
        }
        snapshot.characters = vec![row.clone()];
        snapshot.account.id = "foreign".into();
        assert!(
            plan_exact_refusal(
                1937,
                &body(slots),
                &context(&snapshot, &row, &runtime, &obs)
            )
            .unwrap()
            .is_none()
        );
        snapshot.account.id = row.account_id.clone();
        runtime.backpack_init_sent = false;
        assert!(
            plan_exact_refusal(
                1937,
                &body(slots),
                &context(&snapshot, &row, &runtime, &obs)
            )
            .unwrap()
            .is_none()
        );
        let raw = raw(true);
        let good = view(&raw);
        let prior = EpicChoiceRefusalObservation::checked(&raw, &good).unwrap();
        let mut changed = good.clone();
        changed.generation += 1;
        assert!(
            !prior.same_command(&EpicChoiceRefusalObservation::checked(&raw, &changed).unwrap())
        );
        changed.schedule.classic_enabled = false;
        assert!(EpicChoiceRefusalObservation::checked(&raw, &changed).is_none());
        let mixed=json!({"Revision":1,"MasterEnabled":true,"Events":[{"Id":2636,"Name":"EpicChoice","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":true}]}).to_string();
        assert!(EpicChoiceRefusalObservation::checked(&mixed, &good).is_none());
    }
}
