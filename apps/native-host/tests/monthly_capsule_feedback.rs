use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    monthly_capsule_feedback::{self, Context},
    store::CharacterRecord,
};
use serde_json::Value;

#[test]
#[ignore = "actual fd72 golden capsule rejection flow and eligible non-interception control"]
fn actual_fd72_monthly_capsule_failure_feedback_matches_source() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_CAPSULE_FEEDBACK_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let mut handled = 0;
    let mut feedback = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let before = row.clone();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            town: case["Town"].as_u64().unwrap() as u32,
            area: case["Area"].as_u64().unwrap() as u32,
            now: case["Now"].as_i64().unwrap(),
        };
        let result = monthly_capsule_feedback::rejected(Some(&row), &body, &context).unwrap();
        assert_eq!(row, before, "feedback is read-only");
        if case["Handled"] == false {
            assert!(
                result.is_none(),
                "eligible source success cannot be replaced by a fabricated failure"
            );
            continue;
        }
        handled += 1;
        assert_eq!(
            case["Before"], case["After"],
            "actual rejection must not consume or save"
        );
        let actual = result.unwrap_or_else(|| panic!("missing source rejection {}", case["Name"]));
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            frames.len(),
            "complete failure frame count {}",
            case["Name"]
        );
        feedback += usize::from(actual.len() == 3);
        for (actual, expected) in actual.iter().zip(frames) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(actual.class, expected[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert!(!actual.compressed);
            assert_eq!(
                actual.body,
                expected[16..],
                "complete rejection payload {}",
                case["Name"]
            );
        }
    }
    assert_eq!(handled, 20);
    assert_eq!(feedback, 13);
    println!(
        "NATIVE_MONTHLY_CAPSULE_FEEDBACK_PASS cases=21 handled=20 feedback=13 successControls=1"
    );
}
