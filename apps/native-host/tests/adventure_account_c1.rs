use dof100_native_host::adventure_account::normalized_account;
use serde_json::{Value, json};

#[test]
#[ignore = "actual c1 default record schema from the dedicated account cargo source fixture, Actions only"]
fn actual_csharp_c1_adventure_account_default_schema() {
    let raw =
        std::fs::read(std::env::var("CSHARP_ACCOUNT_CARGO_PURCHASE_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    let schema = &source["AdventureSchema"];
    assert_eq!(
        schema["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    let cases = schema["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for (case, name) in cases
        .iter()
        .zip(["absent", "legacy-missing-gauge", "existing-gauge"])
    {
        assert_eq!(case["Name"], name);
        let previous = (!case["Input"].is_null()).then_some(&case["Input"]);
        let now = case["Now"].as_i64().unwrap();
        assert!(case["Before"].as_i64().unwrap() <= now);
        let normalized = normalized_account(previous, now).unwrap();
        assert_eq!(
            normalized, case["Normalized"],
            "entire current source default record"
        );
        assert_eq!(
            normalized["UniqueGauge"],
            if name == "existing-gauge" { 37 } else { 0 }
        );
        assert_eq!(
            normalized["LoginDays"],
            if name == "absent" { 0 } else { 4 }
        );
        // Native forward-compatible fields survive the c1 default overlay.
        // This is separate from the source's closed typed record comparison.
        let mut future = normalized.clone();
        future["FutureAccountData"] = json!({"retained": true});
        assert_eq!(normalized_account(Some(&future), now).unwrap(), future);
    }
    println!("RUST_C1_ADVENTURE_SCHEMA_SOURCE_PASS cases=3");
}
