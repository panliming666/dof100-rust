use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::{RoomGroundDrop, RoomRuntime},
    stale_ground_pickup,
    store::CharacterRecord,
    town_entry::EntryPacket,
};
use serde_json::Value;

#[test]
#[ignore = "actual fd72 C39-published ground instances and full/helper C43 guard order"]
fn actual_fd72_stale_ground_rejections_preserve_original_instance_and_assets() {
    let bytes = std::fs::read(std::env::var("CSHARP_STALE_GROUND_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    assert_eq!(source["Published"]["Item"], 0);
    assert_eq!(source["Published"]["Picked"], false);
    assert!(!source["PublicationFrames"].as_array().unwrap().is_empty());
    let mut rejected = 0;
    let mut outer = 0;
    for case in cases {
        let view = &case["Runtime"];
        let selected: Option<CharacterRecord> =
            serde_json::from_value(view["Selected"].clone()).unwrap();
        let mut runtime = RoomRuntime {
            phase: view["Phase"].as_str().unwrap().into(),
            map_id: view["MapId"].as_u64().unwrap() as u32,
            ..RoomRuntime::default()
        };
        for drop in view["GroundDrops"].as_array().unwrap() {
            let drop: RoomGroundDrop = serde_json::from_value(drop.clone()).unwrap();
            runtime.ground_drops.insert(drop.key, drop);
        }
        let initial = runtime.clone();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let found = stale_ground_pickup::rejected(
            &runtime,
            selected.as_ref(),
            view["Account"].as_str(),
            &body,
        );
        assert_eq!(runtime, initial, "read-only ground guard");
        // The existing outer owner guard precedes the newly changed private
        // pickup guard. Account mismatch must not turn its Fail20 into Fail22.
        let actual =
            if case["Mode"] == "dispatch" && selected.is_some() && case["CurrentOwner"] == false {
                outer += 1;
                Some(EntryPacket {
                    class: 1,
                    opcode: 43,
                    body: vec![0, 20, 0],
                    compressed: false,
                })
            } else {
                found
            };
        if case["Intercept"] == false {
            assert!(
                actual.is_none(),
                "unknown/short/valid source branches remain unchanged {}",
                case["Name"]
            );
            continue;
        }
        rejected += 1;
        assert_eq!(
            case["Before"], case["After"],
            "complete original assets and save count unchanged"
        );
        assert_eq!(
            case["Runtime"], case["RuntimeAfter"],
            "original ground remains available"
        );
        let actual = actual.unwrap();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), 1);
        let expected = STANDARD.decode(frames[0].as_str().unwrap()).unwrap();
        assert_eq!(actual.class, expected[0]);
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert_eq!(actual.body, expected[16..]);
        assert!(!actual.compressed);
    }
    assert_eq!(rejected, 15);
    assert_eq!(outer, 2);
    let first = cases
        .iter()
        .find(|case| case["Name"] == "original-valid-retry")
        .unwrap();
    assert_ne!(
        first["Before"], first["After"],
        "the original valid retry really commits"
    );
    let key = source["Published"]["Key"].as_u64().unwrap();
    assert!(
        first["RuntimeAfter"]["GroundDrops"]
            .as_array()
            .unwrap()
            .iter()
            .any(|drop| drop["Key"].as_u64() == Some(key) && drop["Picked"] == true)
    );
    let repeat = cases
        .iter()
        .find(|case| case["Name"] == "original-valid-repeat")
        .unwrap();
    assert_eq!(
        repeat["Before"], repeat["After"],
        "source repeat cannot credit twice"
    );
    println!(
        "NATIVE_STALE_GROUND_PASS cases=19 rejected=15 outer20=2 published=actual39 retry=original-instance"
    );
}
