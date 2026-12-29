use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{bag_protection_replay, store::StoreError};
use serde_json::Value;

#[test]
#[ignore = "actual fd72 ReplayBagProtectionAsync/.NET10 ushort boundaries; no MySQL"]
fn actual_fd72_ordered_bag_replay_number_keys_and_lazy_errors() {
    let path = std::env::var("CSHARP_BAG_REPLAY_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() <= 1_048_576);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert!(source["Framework"].as_str().unwrap().starts_with("10."));
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 30);
    let (mut errors, mut total) = (0, 0);
    for case in cases {
        let mut frames = Vec::new();
        let result = bag_protection_replay::replay(case["Raw"].as_str().unwrap(), |packet| {
            frames.push(packet);
            Ok::<_, StoreError>(())
        });
        if case["Error"].is_null() {
            result.unwrap();
        } else {
            assert_eq!(result, Err(StoreError::InvalidRecord));
            errors += 1;
        }
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len(), "{}", case["Name"]);
        for (packet, expected) in frames.iter().zip(expected) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(packet.class, expected[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert_eq!(packet.body, &expected[16..]);
            assert!(!packet.compressed);
        }
        total += frames.len();
    }
    assert_eq!((errors, total), (3, 18));
    println!(
        "\nNATIVE_FD72_BAG_REPLAY_PURE_PASS cases=30 number-keys=24 lazy-errors=3 frames=18 no-mysql=true"
    );
}
