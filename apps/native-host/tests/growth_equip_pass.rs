use dof100_native_host::growth_equip_ticket::pass;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "actual original type13 ApplyCommittedPassFact, JSON byte converter and CN06 day"]
fn actual_fd72_slot_ticket_pass_fact_and_refresh() {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_PASS_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 1_048_576);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_PASS_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["Type"], 13);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 21);
    for case in source["Cases"].as_array().unwrap() {
        let before = case["Before"].as_str().unwrap();
        let count = case["Count"].as_i64().unwrap() as i32;
        let first = case["BeforeSeconds"].as_i64().unwrap();
        let last = case["AfterSeconds"].as_i64().unwrap();
        assert!((0..=1).contains(&(last - first)));
        let actual = pass::apply_source(before, count, first).unwrap();
        let expected = (
            case["Changed"].as_bool().unwrap(),
            case["After"].as_str().unwrap().to_owned(),
        );
        if actual != expected {
            assert_eq!(
                pass::apply_source(before, count, last).unwrap(),
                expected,
                "{}",
                case["Name"]
            );
        }
    }
    assert_eq!(source["ByteCases"].as_array().unwrap().len(), 20);
    for case in source["ByteCases"].as_array().unwrap() {
        let result = pass::canonical_source(case["Input"].as_str().unwrap());
        if case["Error"].is_null() {
            assert_eq!(result.unwrap(), case["Canonical"].as_str().unwrap());
        } else {
            assert!(result.is_err());
        }
    }
    assert_eq!(source["Dates"].as_array().unwrap().len(), 14);
    for date in source["Dates"].as_array().unwrap() {
        assert_eq!(
            pass::day(date["Seconds"].as_i64().unwrap()),
            date["Day"].as_i64().unwrap()
        );
    }
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_PASS_FACT_PASS cases=21 bytes=20 dates=14 type=13 host=false no-mysql=true"
    );
}
