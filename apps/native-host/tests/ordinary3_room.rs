use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_room::{Ordinary3RoomContext, metadata, plan},
    room_loading::RoomRuntime,
    store::CharacterRecord,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn verify(case: &Value) -> (bool, bool, bool) {
    let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    let before: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
    let after: RoomRuntime = serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
    let actual = plan(
        &row,
        &bytes(&case["Body"]),
        &Ordinary3RoomContext {
            selected: case["Selected"].as_bool().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            loopback: case["Loopback"].as_bool().unwrap(),
            siroco_chain_quest: case["SirocoChainQuest"].as_u64().unwrap() as u32,
            runtime: &before,
        },
    )
    .unwrap();
    assert_eq!(
        actual.character, row,
        "original ordinary3 C45 is read-only {}",
        case["Name"]
    );
    assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
    assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
    assert_eq!(
        actual.runtime, after,
        "all source room fields {}",
        case["Name"]
    );
    let frames = case["Frames"].as_array().unwrap();
    assert_eq!(
        actual.packets.len(),
        frames.len(),
        "entire original C45 batch {}",
        case["Name"]
    );
    for (packet, frame) in actual.packets.iter().zip(frames) {
        let frame = bytes(frame);
        assert_eq!(
            encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &packet.body,
                packet.compressed
            )
            .unwrap(),
            frame,
            "every original byte {} op{}",
            case["Name"],
            packet.opcode
        );
    }
    let map = actual
        .packets
        .iter()
        .find(|p| p.class == 0 && p.opcode == 29);
    let moved = map.is_some();
    let revisit = map.is_some_and(|p| p.body.len() == 16);
    let story = before.active_dungeon_route.is_some();
    if moved {
        assert!(actual.runtime.room_kills.is_empty());
        assert_eq!(actual.runtime.killed_by_map, before.killed_by_map);
        assert_eq!(actual.runtime.loaded_rooms, before.loaded_rooms);
        assert_eq!(
            actual.runtime.dungeon_entered_at_ticks,
            before.dungeon_entered_at_ticks
        );
        if story {
            assert_eq!(actual.runtime.phase, "DungeonSelect");
            assert!(
                !actual
                    .packets
                    .iter()
                    .any(|p| p.class == 0 && p.opcode == 36)
            );
            assert_eq!(
                actual.runtime.special_peer_ready_map,
                before.special_peer_ready_map
            );
            assert_eq!(
                actual.runtime.special_peer_published_map,
                before.special_peer_published_map
            );
            assert_eq!(actual.runtime.room_load, before.room_load);
        } else {
            assert_eq!(actual.runtime.phase, "Dungeon");
            assert_eq!(actual.runtime.special_peer_ready_map, 0);
            assert_eq!(actual.runtime.special_peer_published_map, 0);
            assert!(
                actual
                    .packets
                    .iter()
                    .any(|p| p.class == 0 && p.opcode == 36)
            );
        }
    } else {
        assert_eq!(
            actual.runtime, before,
            "rejection/replay leaves pending and all other session fields intact"
        );
    }
    (moved, revisit, story)
}
#[test]
#[ignore = "actual C# ordinary3 C45 base/story room gates and revisit cache; GitHub Actions only"]
fn actual_csharp_ordinary_three_rooms_doors_kills_revisits_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreeRoom"];
    assert_eq!(metadata().unwrap(), data["Metadata"]);
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    let mut moves = 0;
    let mut revisits = 0;
    let mut stories = 0;
    let mut total = 0;
    for case in cases {
        for command in case["Commands"].as_array().unwrap() {
            if command["Opcode"] == 45 {
                let (moved, revisit, story) = verify(command);
                moves += usize::from(moved);
                revisits += usize::from(revisit);
                stories += usize::from(story);
                total += 1;
            }
        }
    }
    let probes = data["ProbeCases"].as_array().unwrap();
    assert_eq!(probes.len(), 87);
    for case in probes {
        let (moved, revisit, story) = verify(case);
        moves += usize::from(moved);
        revisits += usize::from(revisit);
        stories += usize::from(story);
        total += 1;
    }
    assert!(moves > 20);
    assert!(revisits >= 10);
    assert!(stories >= 64);
    println!(
        "RUST_ORDINARY3_ROOM_SOURCE_PASS routes={} probes={} commands={total} moves={moves} revisit={revisits} story={stories} all-bytes=source failure-session=unchanged",
        cases.len(),
        probes.len()
    );
}
