use dof100_native_host::bag_protection;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[test]
#[ignore = "fixed Source catalog export; reports implementation gaps without claiming parity"]
fn actual_fd72_protection_catalog_gap_audit() {
    let bytes = std::fs::read(std::env::var("CSHARP_PROTECTION_CATALOG_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 536_870_912);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Schema"], 1);
    let entries = source["Entries"].as_array().unwrap();
    let mut groups: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    let mut covered = 0;
    for entry in entries {
        let item = entry["Item"].as_i64().unwrap();
        let expected = (
            entry["Start"].as_i64().unwrap() as i32,
            entry["End"].as_i64().unwrap() as i32,
        );
        let actual = bag_protection::known_category(item).unwrap();
        let status = match actual {
            None => {
                missing.push(item);
                1
            }
            Some(range) if range == expected => {
                covered += 1;
                0
            }
            Some(range) => {
                mismatched.push(json!({"Item":item,"Source":expected,"Native":range}));
                2
            }
        };
        for group in entry["Directories"].as_array().unwrap() {
            groups
                .entry(group.as_str().unwrap().to_owned())
                .or_default()[status] += 1;
        }
    }
    println!(
        "\nNATIVE_PROTECTION_CATALOG_AUDIT items={} covered={covered} missing={} mismatched={}",
        entries.len(),
        missing.len(),
        mismatched.len()
    );
    for (name, counts) in &groups {
        println!(
            "NATIVE_PROTECTION_CATALOG_DIRECTORY name={name} covered={} missing={} mismatched={}",
            counts[0], counts[1], counts[2]
        );
    }
    if let Ok(path) = std::env::var("PROTECTION_CATALOG_GAP_JSON") {
        std::fs::write(path,serde_json::to_vec(&json!({"SourceCommit":source["SourceCommit"],"Groups":groups,"Missing":missing,"Mismatched":mismatched})).unwrap()).unwrap();
    }
}
