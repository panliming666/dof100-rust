use dof100_native_host::{room_loading::RoomRuntime, wisdom_pillar::Run};
use serde_json::Value;
pub fn read(value: &Value) -> RoomRuntime {
    let mut input = serde_json::to_value(RoomRuntime::default()).unwrap();
    input
        .as_object_mut()
        .unwrap()
        .extend(value.as_object().unwrap().clone());
    let mut runtime: RoomRuntime = serde_json::from_value(input).unwrap();
    runtime.wisdom = Some(Run {
        boss_map: value["WisdomBossMap"].as_u64().unwrap() as u32,
        pillar_initialized: value["WisdomPillarInitialized"].as_bool().unwrap(),
        loot_granted: value["WisdomLootGranted"].as_bool().unwrap(),
        reward_plan: serde_json::from_value(value["WisdomRewardPlan"].clone()).unwrap(),
        loot_plan: serde_json::from_value(value["WisdomLootPlan"].clone()).unwrap(),
    });
    runtime
}
pub fn compare(actual: &RoomRuntime, expected: &Value) {
    let expected = read(expected);
    assert_eq!(actual.phase, expected.phase);
    assert_eq!(actual.map_id, expected.map_id);
    assert_eq!(actual.room, expected.room);
    assert_eq!(actual.pending_room, expected.pending_room);
    assert_eq!(actual.loaded_rooms, expected.loaded_rooms);
    assert_eq!(actual.room_load, expected.room_load);
    assert_eq!(actual.kills, expected.kills);
    assert_eq!(actual.room_kills, expected.room_kills);
    assert_eq!(actual.killed_by_map, expected.killed_by_map);
    assert_eq!(actual.ground_drops, expected.ground_drops);
    assert_eq!(actual.settlement_started, expected.settlement_started);
    assert_eq!(actual.settlement_published, expected.settlement_published);
    assert_eq!(actual.wisdom, expected.wisdom);
}
