use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::ActorContext,
    ordinary3_exit::{Ordinary3ExitContext, plan},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::io::Read;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn packets(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "entire source exit batch {name}"
    );
    for (packet, frame) in actual.iter().zip(expected) {
        let frame = bytes(frame);
        let native = encode_native_server_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            u16::from_le_bytes(frame[11..13].try_into().unwrap()),
            &packet.body,
            packet.compressed,
        )
        .unwrap();
        if packet.class == 0 && packet.opcode == 342 {
            assert_eq!(&native[..3], &frame[..3]);
            assert_eq!(&native[7..16], &frame[7..16]);
            let mut a = vec![];
            let mut b = vec![];
            flate2::read::ZlibDecoder::new(packet.body.as_slice())
                .read_to_end(&mut a)
                .unwrap();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(a, b, "complete decompressed bitmap {name}");
        } else {
            assert_eq!(
                native, frame,
                "every original exit byte {name} op{}",
                packet.opcode
            );
        }
    }
}
#[test]
#[ignore = "actual C# ordinary dungeon 3 retreat/title-return dispatcher; GitHub Actions only"]
fn actual_csharp_ordinary_three_exit_rest_titles_and_store_rejection() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["OrdinaryThreeExit"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 22);
    let mut rests = 0;
    let mut titles = 0;
    let mut failures = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let before: RoomRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let after: RoomRuntime = serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: case["Actor"]["AdventureName"].as_str().unwrap(),
            adventure_level: case["Actor"]["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: case["Actor"]["SkillContract"].as_bool().unwrap(),
            speech_standing: case["Actor"]["Standing"].as_i64().unwrap() as i32,
            guild_id: 0,
            guild_group: 0,
        };
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: account.clone(),
            characters: vec![row.clone()],
            globals: case["BeforeWorld"].clone(),
        };
        let context = Ordinary3ExitContext {
            selected: case["Selected"].as_bool().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            now_millis: case["NowMillis"].as_i64().unwrap(),
            runtime: &before,
            actor: &actor,
            rest_store_ok: case["RestStoreOk"].as_bool().unwrap(),
            title_store_ok: case["TitleStoreOk"].as_bool().unwrap(),
            pending_clear: false,
            unclaimed_free_card: false,
        };
        let actual = plan(&snapshot, &row, &bytes(&case["Body"]), &context).unwrap();
        assert_eq!(
            actual.runtime, after,
            "all original session fields {}",
            case["Name"]
        );
        let expected: CharacterRecord = serde_json::from_value(if context.selected {
            case["SelectedAfter"].clone()
        } else {
            case["PhysicalAfterRow"].clone()
        })
        .unwrap();
        assert_eq!(
            actual.character.state().unwrap(),
            expected.state().unwrap(),
            "original exit state {}",
            case["Name"]
        );
        let mut metadata = expected;
        metadata.state_json = actual.character.state_json.clone();
        assert_eq!(actual.character, metadata);
        assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
        packets(&actual.packets, &case["Frames"], &case["Name"]);
        if actual.town_rest_reset.is_some() {
            rests += 1;
            assert_eq!(actual.town_rest_reset, Some(600));
            assert_eq!(case["RestAfter"]["LeftMs"], 600000);
            assert_eq!(case["RestAfter"]["Running"], true);
        }
        if actual.title_candidate.is_some() {
            titles += 1;
        }
        if !context.rest_store_ok && !context.title_store_ok {
            failures += 1;
            assert_eq!(
                case["PhysicalBeforeRow"], case["PhysicalAfterRow"],
                "source store failure leaves physical SQL unchanged"
            );
            assert_eq!(actual.character, row);
            assert_eq!(actual.runtime.phase, "Town");
            assert!(
                actual
                    .packets
                    .iter()
                    .any(|p| p.class == 1 && p.opcode == 42 && p.body == [1])
            );
        }
        if case["Variant"] == 20 {
            assert!(actual.rest_candidate.is_some() && actual.title_candidate.is_some());
            assert_eq!(actual.character.state().unwrap()["town_rest_seconds"], 600);
            assert!(
                actual
                    .character
                    .state()
                    .unwrap()
                    .get("title_actions")
                    .is_none()
            );
            assert_eq!(actual.town_rest_reset, Some(600));
        }
        if case["Variant"] == 21 {
            assert!(actual.rest_candidate.is_some() && actual.title_candidate.is_some());
            assert!(
                actual
                    .character
                    .state()
                    .unwrap()
                    .get("town_rest_seconds")
                    .is_none()
            );
            assert_eq!(
                actual.character.state().unwrap()["title_actions"]["6539"],
                1
            );
            assert_eq!(actual.town_rest_reset, None);
        }
    }
    assert!(rests >= 8);
    assert!(titles >= 4);
    assert_eq!(failures, 2);
    println!(
        "RUST_ORDINARY3_EXIT_SOURCE_PASS cases={} rest={rests} title-candidates={titles} original-save-rejection={failures} restore=pre-dungeon retained=all-runtime",
        cases.len()
    );
}
