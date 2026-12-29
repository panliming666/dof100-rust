use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    bag_protection::{self, Plan, Request},
    store::CharacterRecord,
};
use serde_json::Value;

#[test]
#[ignore = "fixed fd72 original four inputs with actual PlanProtection and response encoders"]
fn actual_fd72_known31_plan_and_replies() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_PROTECTION_KNOWN31_PLAN_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 1_048_576);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    assert_eq!(bag_protection::known_category(31).unwrap(), Some((65, 120)));
    for (index, case) in cases.iter().enumerate() {
        let before: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let request = Request {
            opcode: case["Opcode"].as_u64().unwrap() as u16,
            slot: 65,
        };
        let next = match bag_protection::plan(&before, request, 0, bag_protection::known_category)
            .unwrap()
        {
            Plan::Keep => {
                assert!(!case["Changed"].as_bool().unwrap());
                Some(before.state_json)
            }
            Plan::Save(row) => {
                assert!(case["Changed"].as_bool().unwrap());
                Some(row.state_json)
            }
            Plan::Reject => None,
            Plan::Unmapped(_) => panic!("Verified31 remains unclassified at {index}"),
        };
        assert_eq!(next.as_deref(), case["Next"].as_str());
        assert_eq!(next.is_some(), case["Accepted"].as_bool().unwrap());
        let reply = if next.is_some() {
            bag_protection::reply(65)
        } else {
            vec![0, 20, 0]
        };
        assert_eq!(
            reply,
            STANDARD.decode(case["Reply"].as_str().unwrap()).unwrap()
        );
    }
    println!("\nNATIVE_PROTECTION_KNOWN31_PLAN_PASS cases=4 replies=4 no-mysql=true");
}
