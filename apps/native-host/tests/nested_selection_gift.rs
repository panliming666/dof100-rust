use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{dark_remodel, nested_selection_gift, store::CharacterRecord};
use serde_json::Value;
use sha2::{Digest, Sha256};
#[test]
#[ignore = "original nested choices Build/Preview/WriteReceived, complete gear instances and raw state"]
fn actual_fd72_nested_selection_plan_and_receipt() {
    let bytes = std::fs::read(std::env::var("CSHARP_NESTED_SELECTION_PLAN_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 8_388_608);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_NESTED_SELECTION_PLAN_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["Store"], false);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 76);
    let mut accepted = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let plan =
            nested_selection_gift::plan(&row, &body, case["Opcode"].as_u64().unwrap() as u16, now)
                .unwrap();
        assert_eq!(
            plan.is_some(),
            case["Success"].as_bool().unwrap(),
            "case {}",
            case["Name"]
        );
        if let Some(plan) = plan {
            assert_eq!(serde_json::to_value(&plan).unwrap(), case["Plan"]);
            let next = nested_selection_gift::received_candidate(&row, &plan, now)
                .unwrap()
                .unwrap();
            let after: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
            assert_eq!(
                next.state_json, after.state_json,
                "full receipt {}",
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
        "\nNATIVE_FD72_NESTED_SELECTION_PLAN_PASS cases=76 accepted={accepted} products=5 host=false store=false"
    );
}
