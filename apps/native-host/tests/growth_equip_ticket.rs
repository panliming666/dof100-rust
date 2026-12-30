use dof100_native_host::{growth_equip_ticket, store::CharacterRecord};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "original fd72 CommitCompletionTicket; source SQL receipts, native plan only"]
fn actual_fd72_equipment_slot_ticket_plan_and_raw_state() {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_STORE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_STORE_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Store"], true);
    assert_eq!(source["Host"], false);
    assert_eq!(growth_equip_ticket::rules().unwrap().len(), 17);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 34);
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let after: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
        let plan = growth_equip_ticket::plan(
            &before,
            case["Slot"].as_i64().unwrap() as i32,
            case["Item"].as_i64().unwrap(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(plan.character, after, "case={index}");
        assert_eq!(plan.remaining, case["Remaining"].as_i64().unwrap());
        assert_eq!(plan.newly_completed, 2);
        let next = plan.character.state().unwrap();
        assert_eq!(next["accepted_quests"], serde_json::json!([999]));
        assert_eq!(next["equipment_craft"]["65"], Value::Null);
        assert_eq!(next["unsealed"]["65"], Value::Null);
    }
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_TICKET_PLAN_PASS rules=17 cases=34 raw-state=true native-sql=false tcp=false"
    );
}
