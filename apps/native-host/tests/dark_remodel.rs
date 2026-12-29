use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    dark_remodel::{self, GiftPlan},
    store::CharacterRecord,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual original full Build/Preview/Received/Apply with nullable old craft references"]
fn actual_fd72_dark_remodel_nullable_craft_preservation() {
    let bytes = std::fs::read(std::env::var("CSHARP_DARK_REMODEL_NULLABLE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 1_048_576);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        "f1642fd30b6153f24429bd596e120cff5824a631877e89cd4f7326cb810202cd"
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let plan = dark_remodel::plan(&row, &body, 1_800_000_000_000)
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::to_value(&plan.inventory).unwrap(),
            case["Inventory"]
        );
        assert_eq!(
            serde_json::to_value(&plan.rewards).unwrap(),
            case["Rewards"]
        );
        let actual = dark_remodel::apply_dark_product_json(
            &row,
            &plan,
            case["Received"].as_str().unwrap(),
            1_800_000_000_000,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            actual,
            case["After"].as_str().unwrap(),
            "full raw old nullable craft preservation {}",
            case["Name"]
        );
        let state: Value = serde_json::from_str(&actual).unwrap();
        assert_eq!(state["equipment_craft"]["20"], case["Old"]);
    }
    println!("\nNATIVE_FD72_DARK_REMODEL_NULLABLE_PASS cases=4 raw-apply=true host=false");
}

#[test]
#[ignore = "actual fd72 35 native templates, 70 Build plans and 12 ApplyDarkProduct rejection cases; no host claims"]
fn actual_fd72_dark_remodel_complete_plan_and_apply() {
    let bytes = std::fs::read(std::env::var("CSHARP_DARK_REMODEL_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 8_388_608);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        "81d16b9aef7b7b478e700c2774a880d9973c7d81aff926b9fcf3a351e6d99275"
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["Schema"], 1);
    assert_eq!(source["Metadata"].as_array().unwrap().len(), 35);
    for metadata in source["Metadata"].as_array().unwrap() {
        let actual = serde_json::to_value(
            dark_remodel::template(metadata["Box"].as_i64().unwrap())
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        for key in [
            "Box", "Item", "Step", "Minimum", "Maximum", "Category", "Color",
        ] {
            assert_eq!(actual[key], metadata[key], "original template {key}");
        }
    }
    let now = source["Now"].as_i64().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 70);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected: GiftPlan = serde_json::from_value(case["Plan"].clone()).unwrap();
        let plan = dark_remodel::plan(&row, &body, now).unwrap().unwrap();
        assert_eq!(
            plan, expected,
            "complete actual Build plan {}",
            case["Name"]
        );
        assert_eq!(
            dark_remodel::opened(&plan),
            STANDARD.decode(case["Opened"].as_str().unwrap()).unwrap(),
            "full original ACK body"
        );
        let received: Value = serde_json::from_str(case["Received"].as_str().unwrap()).unwrap();
        let target = case["Target"].as_i64().unwrap();
        assert_eq!(
            u64::from(
                dark_remodel::template(plan.source)
                    .unwrap()
                    .unwrap()
                    .durability
            ),
            received["durability"][target.to_string()]
                .as_u64()
                .unwrap_or(0),
            "actual original receipt durability"
        );
        let actual = dark_remodel::apply_dark_product(&row, &plan, &received, now)
            .unwrap()
            .unwrap();
        let expected: Value = serde_json::from_str(case["After"].as_str().unwrap()).unwrap();
        assert_eq!(actual, expected, "full Source Apply state {}", case["Name"]);
        assert_eq!(
            dark_remodel::apply_dark_product_json(
                &row,
                &plan,
                case["Received"].as_str().unwrap(),
                now
            )
            .unwrap()
            .unwrap(),
            case["After"].as_str().unwrap(),
            "full original raw Apply state"
        );
    }
    let rejected = source["Rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 12);
    for case in rejected {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let plan: GiftPlan = serde_json::from_value(case["Plan"].clone()).unwrap();
        let received: Value = serde_json::from_str(case["Received"].as_str().unwrap()).unwrap();
        assert!(
            dark_remodel::apply_dark_product(&row, &plan, &received, now)
                .unwrap()
                .is_none(),
            "actual Source application rejection {}",
            case["Name"]
        );
    }
    println!(
        "\nNATIVE_FD72_DARK_REMODEL_PASS templates=35 plans=70 rejected=12 raw-apply=true host=false"
    );
}
