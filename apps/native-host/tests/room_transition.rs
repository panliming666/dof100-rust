use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_transition::{RoomTransitionContext, RoomTransitionRuntime, metadata, plan},
    store::CharacterRecord,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;

fn verify(step: &Value) -> (usize, usize) {
    assert_eq!(step["Opcode"], 45);
    let row: CharacterRecord = serde_json::from_value(step["Row"].clone()).unwrap();
    let after: CharacterRecord = serde_json::from_value(step["PhysicalAfterRow"].clone()).unwrap();
    let runtime: RoomTransitionRuntime =
        serde_json::from_value(step["BeforeRuntime"].clone()).unwrap();
    let expected: RoomTransitionRuntime =
        serde_json::from_value(step["AfterRuntime"].clone()).unwrap();
    let context = RoomTransitionContext {
        selected: step["Selected"].as_bool().unwrap(),
        current_owner: step["CurrentOwner"].as_bool().unwrap(),
        now: step["Now"].as_i64().unwrap(),
        runtime: &runtime,
    };
    let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
    let actual = plan(&row, &body, &context).unwrap();
    assert_eq!(
        actual.runtime, expected,
        "all C45 runtime fields {}",
        step["Name"]
    );
    assert_eq!(actual.character, row, "C45 retains exact physical row");
    assert_eq!(
        row, after,
        "actual source C45 is a read-only role command {}",
        step["Name"]
    );
    assert_eq!(
        step["BeforeWorld"], step["AfterWorld"],
        "actual source C45 leaves account globals unchanged {}",
        step["Name"]
    );
    let frames = step["Frames"].as_array().unwrap();
    assert_eq!(
        actual.packets.len(),
        frames.len(),
        "complete command output {}",
        step["Name"]
    );
    let mut revisit = 0;
    for (packet, frame) in actual.packets.iter().zip(frames) {
        let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
        let sequence = u16::from_le_bytes(frame[11..13].try_into().unwrap());
        assert_eq!(
            encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode
                },
                sequence,
                &packet.body,
                packet.compressed
            )
            .unwrap(),
            frame,
            "complete original C45 response {} op{}",
            step["Name"],
            packet.opcode
        );
        if packet.class == 0 && packet.opcode == 29 && packet.body.len() == 16 {
            revisit += 1;
            assert!(actual.runtime.pending_room.is_none());
        }
    }
    if frames.len() == 3 {
        assert_eq!((actual.packets[0].class, actual.packets[0].opcode), (1, 45));
        assert_eq!((actual.packets[1].class, actual.packets[1].opcode), (0, 29));
        assert_eq!((actual.packets[2].class, actual.packets[2].opcode), (0, 36));
        assert!(actual.runtime.room_kills.is_empty());
        assert_eq!(actual.runtime.killed_by_map, runtime.killed_by_map);
        assert_eq!(actual.runtime.loaded_rooms, runtime.loaded_rooms);
    }
    (frames.len(), revisit)
}

#[test]
#[ignore = "actual C# tutorial room dispatcher and source templates; GitHub Actions only"]
fn actual_csharp_tutorial_room_transition_routes_revisits_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["RoomTransition"];
    assert_eq!(
        metadata().unwrap(),
        data["Metadata"],
        "original 7115 templates, not ordinary map substitution"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let mut moves = 0;
    let mut revisit = 0;
    let mut silent = 0;
    for case in cases {
        assert_eq!(
            case["Runtime"]["Phase"], "Dungeon",
            "source fixture loaded through real C4/C120/C37"
        );
        for step in case["Commands"].as_array().unwrap() {
            if step["Opcode"] == 45 {
                let (frames, cached) = verify(step);
                moves += 1;
                revisit += cached;
                if frames == 0 {
                    silent += 1;
                }
            }
        }
    }
    let projections = data["ProjectionCases"].as_array().unwrap();
    assert_eq!(projections.len(), 68);
    for step in projections {
        let (_, cached) = verify(step);
        revisit += cached;
    }
    let guards = data["GuardCases"].as_array().unwrap();
    assert_eq!(guards.len(), 6);
    for step in guards {
        let (frames, _) = verify(step);
        assert_eq!(frames, 1);
        assert_eq!(step["BeforeRuntime"], step["AfterRuntime"]);
    }
    assert!(moves > 100);
    assert!(revisit >= 34);
    assert!(silent >= 54);
    println!(
        "RUST_ROOM_TRANSITION_SOURCE_PASS routes={} commands={moves} explicit-filter={} guards={} revisit={revisit} silent={silent} source=c4,c120,c37,c45",
        cases.len(),
        projections.len(),
        guards.len()
    );
}
