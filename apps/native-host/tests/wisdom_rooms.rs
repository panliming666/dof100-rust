use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::{RoomLoadingContext, RoomRuntime},
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    wisdom_pillar::{Run, loading, movement},
};
use serde_json::Value;

fn runtime(value: &Value) -> RoomRuntime {
    let mut input = serde_json::to_value(RoomRuntime::default()).unwrap();
    input
        .as_object_mut()
        .unwrap()
        .extend(value.as_object().unwrap().clone());
    let mut result: RoomRuntime = serde_json::from_value(input).unwrap();
    result.wisdom = Some(Run {
        boss_map: value["WisdomBossMap"].as_u64().unwrap() as u32,
        pillar_initialized: value["WisdomPillarInitialized"].as_bool().unwrap(),
        loot_granted: value["WisdomLootGranted"].as_bool().unwrap(),
        reward_plan: serde_json::from_value(value["WisdomRewardPlan"].clone()).unwrap(),
        loot_plan: serde_json::from_value(value["WisdomLootPlan"].clone()).unwrap(),
    });
    result
}
fn frames(actual: &[EntryPacket], case: &Value) {
    let expected = case["Frames"].as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "packet count {}",
        case["Name"]
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(
            (actual.class, actual.opcode),
            (
                expected[0],
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            ),
            "order {index}"
        );
        assert_eq!(
            actual.body,
            expected[16..],
            "complete body {} index={index} op={}",
            case["Name"],
            actual.opcode
        );
    }
}
fn volatile(actual: &RoomRuntime, value: &Value) {
    let expected = runtime(value);
    assert_eq!(actual.phase, expected.phase);
    assert_eq!(actual.map_id, expected.map_id);
    assert_eq!(actual.room, expected.room);
    assert_eq!(actual.pending_room, expected.pending_room);
    assert_eq!(actual.loaded_rooms, expected.loaded_rooms);
    assert_eq!(actual.room_kills, expected.room_kills);
    assert_eq!(actual.killed_by_map, expected.killed_by_map);
    assert_eq!(actual.room_load, expected.room_load);
    assert_eq!(actual.wisdom, expected.wisdom);
}

#[test]
#[ignore = "actual fd72 paid Wisdom flow, C37 and C45 complete response/state"]
fn actual_fd72_wisdom_loading_and_boss_room_publication() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let mut cases = 0;
    for family in source["WisdomFlow"]["Families"].as_array().unwrap() {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| matches!(c["Opcode"].as_u64(), Some(37 | 45)))
        {
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let mut state = runtime(&case["RuntimeBefore"]);
            let now = case["Now"].as_i64().unwrap();
            let mut packets = vec![];
            if case["Opcode"] == 37 {
                loading::execute(
                    &mut state,
                    Some(&row),
                    &RoomLoadingContext {
                        current_owner: true,
                        now,
                        has_room: true,
                        room_type: Some(128),
                        skill_contract: false,
                        privilege_enabled: false,
                        privilege_until: 0,
                    },
                    false,
                    |_, packet| {
                        packets.push(packet);
                        Ok(())
                    },
                )
                .unwrap();
            } else {
                let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
                movement::execute(&mut state, Some(&row), true, &body, now, true, |_, p| {
                    packets.push(p);
                    Ok(())
                })
                .unwrap();
                // Source C45 has four publication stages. Each failure keeps
                // precisely the already adopted source prefix in live state.
                for stop in 0..packets.len() {
                    let mut failed = runtime(&case["RuntimeBefore"]);
                    let mut count = 0;
                    assert_eq!(
                        movement::execute(
                            &mut failed,
                            Some(&row),
                            true,
                            &body,
                            now,
                            true,
                            |_, _| {
                                if count == stop {
                                    return Err(StoreError::Unavailable);
                                }
                                count += 1;
                                Ok(())
                            }
                        ),
                        Err(StoreError::Unavailable)
                    );
                    assert_eq!(count, stop);
                    assert_eq!(
                        failed.wisdom.as_ref().unwrap().pillar_initialized,
                        stop >= 2
                    );
                    assert_eq!(
                        failed.pending_room,
                        if stop >= 2 {
                            Some([1, 0, state.map_id])
                        } else {
                            None
                        }
                    );
                    assert_eq!(failed.room_load, stop >= 3);
                }
            }
            frames(&packets, case);
            volatile(&state, &case["RuntimeAfter"]);
            cases += 1;
        }
    }
    assert_eq!(cases, 6);
    println!("NATIVE_FD72_WISDOM_ROOMS_PASS source-cases=6 complete-bodies=true");
}

#[test]
#[ignore = "original fd72 C37/C45 throwing-stream prefixes, immutable paid runs"]
fn actual_fd72_wisdom_room_original_send_failures() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 9);
    for family in families {
        let case = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["Name"] == family["Target"])
            .unwrap();
        assert_eq!(case["Error"], "IOException");
        assert!(
            case["Before"] == case["After"],
            "room publication must not change SQL/documents"
        );
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let mut state = runtime(&case["RuntimeBefore"]);
        let stop = family["Stop"].as_u64().unwrap() as usize;
        let mut packets = vec![];
        let mut publish = |_: &RoomRuntime, packet| {
            if packets.len() == stop {
                return Err(StoreError::Unavailable);
            }
            packets.push(packet);
            Ok(())
        };
        let now = case["Now"].as_i64().unwrap();
        let result = if case["Opcode"] == 37 {
            loading::execute(
                &mut state,
                Some(&row),
                &RoomLoadingContext {
                    current_owner: true,
                    now,
                    has_room: true,
                    room_type: Some(128),
                    skill_contract: false,
                    privilege_enabled: false,
                    privilege_until: 0,
                },
                false,
                &mut publish,
            )
        } else {
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            movement::execute(&mut state, Some(&row), true, &body, now, true, &mut publish)
        };
        assert_eq!(result, Err(StoreError::Unavailable));
        assert_eq!(packets.len(), stop);
        frames(&packets, case);
        volatile(&state, &case["RuntimeAfter"]);
        assert_eq!(
            state.pc_room_buff,
            case["RuntimeAfter"]["PcRoomBuff"].as_u64().unwrap_or(0) as u32
        );
    }
    println!("NATIVE_FD72_WISDOM_ROOM_IO_PASS cases=9 actual-prefix=true volatile=true");
}
