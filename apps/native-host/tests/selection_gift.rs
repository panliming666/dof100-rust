use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{dark_remodel, selection_gift, store::CharacterRecord};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual fd72 ordinary selection Build/Preview/WriteReceived; no SQL or host claim"]
fn actual_fd72_ordinary_selection_plan_and_receipt() {
    let bytes = std::fs::read(std::env::var("CSHARP_SELECTION_GIFT_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 8_388_608);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_SELECTION_GIFT_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["Store"], false);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 45);
    let mut accepted = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let actual =
            selection_gift::plan(&row, &body, case["Opcode"].as_u64().unwrap() as u16, now)
                .unwrap();
        assert_eq!(
            actual.is_some(),
            case["Success"].as_bool().unwrap(),
            "plan {}",
            case["Name"]
        );
        if let Some(plan) = actual {
            assert_eq!(
                serde_json::to_value(&plan).unwrap(),
                case["Plan"],
                "complete plan {}",
                case["Name"]
            );
            let received = selection_gift::received_candidate(&row, &plan, now)
                .unwrap()
                .unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["Written"].clone()).unwrap();
            assert_eq!(
                received.state_json, expected.state_json,
                "full raw receipt {}",
                case["Name"]
            );
            assert_eq!(
                dark_remodel::opened(&plan),
                STANDARD.decode(case["Opened"].as_str().unwrap()).unwrap()
            );
            accepted += 1;
        }
    }
    println!(
        "\nNATIVE_FD72_ORDINARY_SELECTION_PLAN_PASS cases=45 accepted={accepted} host=false store=false"
    );
}
