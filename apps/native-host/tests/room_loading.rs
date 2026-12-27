use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::{
        NativeRoomLoadingCatalog, RoomLoadingContext, RoomRuntime, pc_room_transition,
        plan_loading, preserved_life,
    },
    store::CharacterRecord,
    town_entry::EntryPacket,
};
use serde_json::Value;

fn equal_packets(actual: &[EntryPacket], expected: &Value, name: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "source full batch count {name}"
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert!(expected.len() >= 16);
        assert_eq!(actual.class, expected[0], "source class {name} #{index}");
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap()),
            "source opcode {name} #{index}"
        );
        assert_eq!(
            actual.body,
            expected[16..],
            "source complete body {name} #{index} op{}",
            actual.opcode
        );
    }
}

#[test]
#[ignore = "actual pinned C# C4/C120/C37 and C42/C16 ordinary dispatcher; GitHub Actions only"]
fn actual_csharp_room_loading_routes_replays_guards_and_pc_days() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["RoomLoading"];
    assert_eq!(
        NativeRoomLoadingCatalog::metadata().unwrap(),
        data["Metadata"]
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 43);
    let mut accepted = 0;
    let mut replay = 0;
    let mut ordinary = false;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let context = RoomLoadingContext {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            has_room: case["HasRoom"].as_bool().unwrap(),
            room_type: Some(case["RoomType"].as_u64().unwrap() as u8),
            skill_contract: case["SkillContract"].as_bool().unwrap(),
            privilege_enabled: case["PrivilegeEnabled"].as_bool().unwrap(),
            privilege_until: case["PrivilegeUntil"].as_i64().unwrap(),
        };
        let plan = plan_loading(
            case["Selected"].as_bool().unwrap().then_some(&row),
            &runtime,
            &context,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&plan.runtime).unwrap(),
            case["Runtime"],
            "source run state {name}"
        );
        assert_eq!(
            row.state().unwrap(),
            final_row.state().unwrap(),
            "source loading preserves saved fatigue,inventory,skills {name}"
        );
        assert_eq!(
            case["InputWorld"], case["AfterWorld"],
            "generic admitted loading has no hidden account write {name}"
        );
        let mut packets = plan.packets;
        if plan.accepted {
            accepted += 1;
            assert_eq!(plan.first_load, runtime.phase == "DungeonSelect");
            if !plan.first_load {
                replay += 1;
            }
            assert_eq!(
                plan.runtime.dungeon_entered_at_ticks, runtime.dungeon_entered_at_ticks,
                "C37 must retain trusted C16 run identity {name}"
            );
            assert!(plan.runtime.pending_room.is_none());
            if let Some(life) = preserved_life(&row, &plan.runtime) {
                packets.push(life);
            }
        } else {
            assert!(!plan.first_load);
            assert_eq!(
                plan.runtime, runtime,
                "failed or late loading keeps complete runtime {name}"
            );
        }
        equal_packets(&packets, &case["Frames"], name);
        if case["Variant"].as_u64() == Some(42) {
            assert_eq!(runtime.dungeon_id, 3);
            assert!(plan.accepted);
            ordinary = true;
        }
    }
    assert_eq!(accepted, 34);
    assert_eq!(replay, 2);
    assert!(ordinary);
    let pc = data["PcCases"].as_array().unwrap();
    assert_eq!(pc.len(), 48);
    for case in pc {
        let (buff, packets) = pc_room_transition(
            case["Previous"].as_u64().unwrap() as u32,
            Some(case["RoomType"].as_u64().unwrap() as u8),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(u64::from(buff), case["Current"].as_u64().unwrap());
        equal_packets(&packets, &case["Frames"], "frozen PC buff day/grade");
    }
    println!(
        "NATIVE_ROOM_LOADING_CSHARP_PASS cases=43 routes=18 ordinary=3 pc-days=48 current-owner=actual replay=full pending=source run=retained"
    );
}
