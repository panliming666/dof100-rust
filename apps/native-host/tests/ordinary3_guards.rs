use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_session::{OrdinaryCommandContext, guard_only},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;

#[test]
#[ignore = "actual original ordinary3 nonDungeon guards and full-dispatch evidence; Actions only"]
fn actual_csharp_ordinary_three_non_dungeon_guards_key_order_and_no_mutation() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["OrdinaryThreeNetworkGuards"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 18);
    let meta = &source["Game"]["OrdinaryThreeCombat"];
    let mut denied = 0;
    let mut silent = 0;
    let mut retired = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: case["BeforeRevision"].as_i64().unwrap(),
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: vec![row.clone()],
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let context = OrdinaryCommandContext {
            opcode: case["Opcode"].as_u64().unwrap() as u16,
            body: &body,
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            scene_power_authority: None,
            fd72_stale_ground_feedback: false,
            battle_pass_open: case["BattlePassOpen"].as_bool().unwrap(),
            journey_visible: case["JourneyVisible"].as_bool().unwrap(),
            pickup_rules: &case["PickupRules"],
            guild: (0, 0),
            equipment_percent: meta["Scales"]["Equipment"].as_i64().unwrap() as i32,
            world_percent: meta["Scales"]["World"].as_i64().unwrap() as i32,
            arad_refresh_at: 0,
        };
        let actual = guard_only(
            &snapshot,
            &row,
            &runtime,
            &context,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap()
        .expect("nonDungeon core-only route");
        let frames = case["CoreFrames"].as_array().unwrap();
        assert_eq!(actual.len(), frames.len());
        for (packet, frame) in actual.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            let encoded = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            assert_eq!(
                encoded, frame,
                "exact invalid-phase core guard {}",
                case["Name"]
            );
        }
        assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterCoreRow"]);
        assert_eq!(case["BeforeWorld"], case["AfterCoreWorld"]);
        assert_eq!(case["BeforeRevision"], case["AfterCoreRevision"]);
        assert_eq!(case["RuntimeBefore"], case["RuntimeAfterCore"]);
        if actual.is_empty() {
            silent += 1;
        } else {
            denied += 1;
            assert_eq!(actual.len(), 1);
            assert_eq!(actual[0].class, 1);
            assert_eq!(
                actual[0].body,
                if context.current_owner {
                    vec![0, 22, 0]
                } else {
                    vec![0, 20, 0]
                }
            );
        }
        if !context.current_owner {
            retired += 1;
        }
        // Full Dispatch evidence is kept separately: the host must still run
        // its common post hooks, rather than returning from the entire loop.
        assert!(case["Frames"].is_array());
    }
    assert_eq!((silent, denied, retired), (12, 6, 3));
    println!(
        "NATIVE_ORDINARY3_NETWORK_GUARD_CSHARP_PASS cases=18 silence={silent} guard-replies={denied} retired={retired} no-SQL-mutation=true full-post-evidence=retained"
    );
}
