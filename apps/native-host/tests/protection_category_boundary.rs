use dof100_native_host::{
    bag_protection::{self, Plan, Request},
    store::CharacterRecord,
};
use serde_json::Value;

#[test]
#[ignore = "fixed fd72 original pure category boundary; explicitly not complete category admission"]
fn actual_fd72_protection_unimplemented_category_boundary() {
    let bytes = std::fs::read(std::env::var("CSHARP_PROTECTION_CATEGORY_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 1_048_576);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    // Retain the original Unmapped3/clear1 as historical provider evidence.
    // Actual current production31 admission has its own four-input parity test.
    let historical = |_: i64| Ok(None);
    for (index, case) in cases.iter().enumerate() {
        assert_eq!(
            (case["Start"].as_i64(), case["End"].as_i64()),
            (Some(65), Some(120))
        );
        assert_eq!(case["Accepted"], index != 2);
        assert_eq!(case["Changed"], matches!(index, 0 | 3));
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let request = Request {
            opcode: case["Opcode"].as_u64().unwrap() as u16,
            slot: 65,
        };
        match bag_protection::plan(&row, request, 0, historical).unwrap() {
            Plan::Unmapped(31) => assert_ne!(index, 3),
            Plan::Save(next) => {
                assert_eq!(index, 3);
                assert_eq!(next.state_json, case["Next"].as_str().unwrap());
            }
            _ => panic!("Unexpected explicit implementation boundary case {index}"),
        }
    }
    println!(
        "\nNATIVE_PROTECTION_CATEGORY_BOUNDARY_PASS cases=4 unmapped=3 clear=1 source-rejection-not-assumed=true"
    );
}
