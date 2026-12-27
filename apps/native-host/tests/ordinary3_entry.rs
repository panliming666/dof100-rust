use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::ActorContext,
    ordinary3_entry::{Ordinary3Context, plan, save_failed},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::collections::BTreeSet;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn packets(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "complete C16 batch {name}");
    for (packet, frame) in actual.iter().zip(expected) {
        let frame = bytes(frame);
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
            "every original C16 byte {name} op{}",
            packet.opcode
        );
    }
}
fn verify(case: &Value, account: &AccountRecord) -> (bool, u32) {
    let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    let store_rejected = case["StoreRejected"].as_bool().unwrap_or(false);
    let expected: CharacterRecord = serde_json::from_value(if store_rejected {
        case["SelectedAfter"].clone()
    } else {
        case["PhysicalAfterRow"].clone()
    })
    .unwrap();
    let runtime: RoomRuntime = serde_json::from_value(case["RoomBefore"].clone()).unwrap();
    let expected_runtime: RoomRuntime = serde_json::from_value(case["RoomAfter"].clone()).unwrap();
    let data = &case["Actor"];
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: data["AdventureName"].as_str().unwrap(),
        adventure_level: data["AdventureLevel"].as_u64().unwrap() as u8,
        has_room: true,
        black_diamond: false,
        skill_contract: data["SkillContract"].as_bool().unwrap(),
        speech_standing: data["Standing"].as_i64().unwrap() as i32,
        guild_id: 0,
        guild_group: 0,
    };
    let snapshot = NativeAccountSnapshot {
        revision: 0,
        globals: case["BeforeWorld"].clone(),
        account: account.clone(),
        characters: vec![row.clone()],
    };
    let context = Ordinary3Context {
        selected: case["Selected"].as_bool().unwrap(),
        current_owner: case["CurrentOwner"].as_bool().unwrap(),
        now: case["Now"].as_i64().unwrap(),
        entered_ticks: case["EnteredTicks"].as_i64().unwrap(),
        loopback: case["Loopback"].as_bool().unwrap(),
        runtime: &runtime,
        actor: &actor,
    };
    let actual = if store_rejected {
        assert_eq!(
            case["PhysicalBeforeRow"], case["PhysicalAfterRow"],
            "actual source store rejection rolls back all role changes"
        );
        save_failed(&row, &runtime).unwrap()
    } else {
        plan(&snapshot, &row, &bytes(&case["Body"]), &context).unwrap()
    };
    if !actual.admitted {
        assert_eq!(
            actual.character, row,
            "denied source commands retain the exact selected JSON"
        );
    }
    if store_rejected {
        assert_eq!(
            case["BeforeRevision"], case["AfterRevision"],
            "actual source store failure rolls back the world revision"
        );
    }
    assert_eq!(
        actual.character.state().unwrap(),
        expected.state().unwrap(),
        "source physical entry update {}",
        case["Name"]
    );
    let mut metadata = expected;
    metadata.state_json = actual.character.state_json.clone();
    assert_eq!(actual.character, metadata);
    assert_eq!(
        actual.runtime, expected_runtime,
        "source complete run identity/reset and retained state {}",
        case["Name"]
    );
    packets(&actual.packets, &case["CommandFrames"], &case["Name"]);
    assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
    if actual.admitted {
        assert_eq!(actual.runtime.phase, "DungeonSelect");
        assert_eq!(actual.runtime.dungeon_id, 3);
        assert_eq!(actual.runtime.dungeon_difficulty, 0);
        assert!(
            actual.runtime.room_kills.is_empty()
                && actual.runtime.killed_by_map.is_empty()
                && actual.runtime.loaded_rooms.is_empty()
        );
        assert!(
            !actual.runtime.player_dead
                && !actual.runtime.settlement_started
                && !actual.runtime.settlement_published
        );
        assert!(actual.runtime.pending_room.is_some());
        assert_eq!(actual.runtime.pre_dungeon_town, runtime.town);
        assert_eq!(actual.runtime.pre_dungeon_area, runtime.area);
        assert_eq!(actual.runtime.pre_dungeon_x, runtime.x);
        assert_eq!(actual.runtime.pre_dungeon_y, runtime.y);
    }
    (actual.admitted, actual.runtime.map_id)
}
#[test]
#[ignore = "actual C# ordinary dungeon 3 entry and persistent fatigue planner; GitHub Actions only"]
fn actual_csharp_ordinary_three_entry_fatigue_maze_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownMovement"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["EntryCases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for case in cases {
        assert_eq!(verify(case, &account), (true, 58548));
    }
    let probes = data["EntryProbeCases"].as_array().unwrap();
    assert_eq!(probes.len(), 22);
    let mut maps = BTreeSet::new();
    let mut admitted = 0;
    let mut denied = 0;
    for case in probes {
        let (entered, map) = verify(case, &account);
        if entered {
            admitted += 1;
            maps.insert(map);
        } else {
            denied += 1;
        }
    }
    assert_eq!(maps, BTreeSet::from([58548, 76121, 76131, 655811, 655815]));
    assert_eq!(admitted, 11);
    assert_eq!(denied, 11);
    println!(
        "RUST_ORDINARY3_ENTRY_SOURCE_PASS routes={} probes={} admitted={admitted} denied={denied} maps={} difficulty=forced-zero fatigue=atomic,last-point reset=source",
        cases.len(),
        probes.len(),
        maps.len()
    );
}
