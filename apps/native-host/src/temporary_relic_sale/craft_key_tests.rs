use super::source_crafting;
use serde_json::{Map, Value};

#[test]
#[ignore = "actual fd72 GetCraftState integer key and null/alias dictionary evidence"]
fn actual_fd72_relic_craft_dictionary_keys_match_source() {
    let bytes = std::fs::read(std::env::var("CSHARP_RELIC_CRAFT_KEYS_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 1_048_576);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 27);
    let mut rejected = 0;
    for case in cases {
        let state: Value = serde_json::from_str(case["State"].as_str().unwrap()).unwrap();
        let result = source_crafting(&state);
        if case["Error"].is_null() {
            let mut actual = Map::new();
            for (key, value) in result.unwrap() {
                actual.insert(key.to_string(), serde_json::to_value(value).unwrap());
            }
            assert_eq!(
                Value::Object(actual),
                case["Parsed"],
                "entire typed dictionary {}",
                case["Name"]
            );
        } else {
            assert!(
                result.is_err(),
                "original dictionary rejection {}",
                case["Name"]
            );
            rejected += 1;
        }
    }
    assert!(rejected >= 8);
    println!("NATIVE_TEMPORARY_RELIC_CRAFT_KEYS_PASS cases=27 mysql=false tcp=false");
}
