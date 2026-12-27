use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
    town_movement::{
        TownMovementContext, TownMovementRuntime, held_wait_millis, metadata, plan, poll_held,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::io::Read;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn packets(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "all command frames {name}");
    for (packet, frame) in actual.iter().zip(expected) {
        let frame = bytes(frame);
        let sequence = u16::from_le_bytes(frame[11..13].try_into().unwrap());
        let native = encode_native_server_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            sequence,
            &packet.body,
            packet.compressed,
        )
        .unwrap();
        if packet.class == 0 && packet.opcode == 342 {
            assert_eq!(&native[..3], &frame[..3]);
            assert_eq!(&native[7..16], &frame[7..16]);
            let mut a = Vec::new();
            let mut b = Vec::new();
            flate2::read::ZlibDecoder::new(packet.body.as_slice())
                .read_to_end(&mut a)
                .unwrap();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(a, b);
        } else {
            assert_eq!(
                native, frame,
                "all source movement bytes {name} op{}",
                packet.opcode
            );
        }
    }
}
fn verify(case: &Value, account: &AccountRecord) -> usize {
    let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    let runtime: TownMovementRuntime =
        serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
    let snapshot = NativeAccountSnapshot {
        revision: 0,
        globals: case["BeforeWorld"].clone(),
        account: account.clone(),
        characters: vec![row.clone()],
    };
    let selected = case["Selected"].as_bool().unwrap();
    let context = TownMovementContext {
        current_owner: case["CurrentOwner"].as_bool().unwrap(),
        now: case["Now"].as_i64().unwrap(),
        tick: case["Tick"].as_i64().unwrap(),
        runtime: &runtime,
    };
    let actual = plan(
        &snapshot,
        selected.then_some(&row),
        case["Opcode"].as_u64().unwrap() as u16,
        &bytes(&case["Body"]),
        &context,
    )
    .unwrap();
    if matches!(case["Opcode"].as_u64(), Some(35 | 36 | 623)) {
        let local = dof100_native_host::town_movement::plan_movement(
            selected.then_some(&row),
            case["Opcode"].as_u64().unwrap() as u16,
            &bytes(&case["Body"]),
            &context,
        )
        .unwrap();
        assert_eq!(local.runtime, actual.runtime);
        assert_eq!(local.character, actual.character);
        packets(&local.packets, &case["CommandFrames"], &case["Name"]);
    }
    let mut shared: dof100_native_host::room_loading::RoomRuntime =
        serde_json::from_value(case["RoomBefore"].clone()).unwrap();
    assert_eq!(shared.movement_view(), runtime, "one source movement view");
    shared.apply_movement(actual.runtime.clone());
    let mut source_after: dof100_native_host::room_loading::RoomRuntime =
        serde_json::from_value(case["RoomAfter"].clone()).unwrap();
    source_after.apply_movement(actual.runtime.clone());
    assert_eq!(
        shared, source_after,
        "source retains unrelated room/run fields {}",
        case["Name"]
    );
    assert_eq!(
        serde_json::to_value(&actual.runtime).unwrap(),
        case["AfterRuntime"],
        "every core movement field {}",
        case["Name"]
    );
    assert_eq!(actual.character, selected.then_some(row.clone()));
    let after: CharacterRecord = serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
    assert_eq!(row, after, "movement in the admitted lane is read only");
    assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
    packets(&actual.packets, &case["CommandFrames"], &case["Name"]);
    if let Some(motion) = actual.runtime.seria_motion {
        assert_eq!(
            motion.due().unwrap(),
            case["MotionDue"].as_i64().unwrap(),
            "original held-key prediction"
        );
    }
    actual.packets.len()
}
#[test]
#[ignore = "actual C# town movement/portal/selector dispatcher; GitHub Actions only"]
fn actual_csharp_town_movement_portal_and_selector() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownMovement"];
    assert_eq!(metadata().unwrap(), data["Metadata"]);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let mut commands = 0;
    let mut silent = 0;
    for case in cases {
        let selected = &case["SelectionRuntime"];
        assert_eq!(selected["Town"], 38);
        assert_eq!(selected["Area"], 1);
        assert_eq!(selected["InLoginRoom"], true);
        assert_eq!(selected["ChannelEntryAreaPending"], false);
        assert_eq!(selected["SeriaEntryTown"], 0);
        assert_eq!(selected["BackpackInitSent"], true);
        for step in case["Commands"].as_array().unwrap() {
            if matches!(step["Opcode"].as_u64(), Some(35 | 623 | 36 | 15)) {
                let count = verify(step, &account);
                commands += 1;
                if count == 0 {
                    silent += 1;
                }
            }
        }
    }
    let probes = data["ProbeCases"].as_array().unwrap();
    assert_eq!(probes.len(), 24);
    for case in probes {
        verify(case, &account);
    }
    let held = data["HeldCases"].as_array().unwrap();
    assert_eq!(held.len(), 4);
    for case in held {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let runtime: TownMovementRuntime =
            serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let context = TownMovementContext {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            tick: case["Tick"].as_i64().unwrap(),
            runtime: &runtime,
        };
        assert_eq!(
            held_wait_millis(Some(&row), &runtime, context.tick).unwrap(),
            case["WaitMilliseconds"].as_u64().unwrap()
        );
        let actual = poll_held(Some(&row), &context).unwrap();
        assert_eq!(
            serde_json::to_value(actual.runtime).unwrap(),
            case["AfterRuntime"],
            "idle held callback {}",
            case["Name"]
        );
        assert_eq!(actual.character, Some(row.clone()));
        assert_eq!(
            serde_json::from_value::<CharacterRecord>(case["PhysicalAfterRow"].clone()).unwrap(),
            row
        );
        assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
        packets(&actual.packets, &case["CommandFrames"], &case["Name"]);
    }
    assert_eq!(commands, 162);
    assert!(silent >= 54);
    println!(
        "RUST_TOWN_MOVEMENT_SOURCE_PASS routes={} movement-commands={commands} probes={} silent={silent} door=held,movement,late portal=source selector=quest-sync",
        cases.len(),
        probes.len()
    );
}
