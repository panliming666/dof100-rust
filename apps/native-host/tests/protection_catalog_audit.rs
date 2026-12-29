use dof100_native_host::bag_protection;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    schema: u8,
    entries: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    item: i64,
    start: i32,
    end: i32,
    directories: Vec<String>,
}

#[test]
#[ignore = "fixed Source catalog export; reports implementation gaps without claiming parity"]
fn actual_fd72_protection_catalog_gap_audit() {
    let file =
        std::fs::File::open(std::env::var("CSHARP_PROTECTION_CATALOG_JSON").unwrap()).unwrap();
    assert!(file.metadata().unwrap().len() < 536_870_912);
    // Skip the large original Allowed checks when generating the gap report;
    // those checks remain immutable input for the selected production batch.
    let source: Catalog = serde_json::from_reader(std::io::BufReader::new(file)).unwrap();
    assert_eq!(
        source.source_commit,
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source.schema, 1);
    let entries = &source.entries;
    let mut groups: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    let mut covered = 0;
    for entry in entries {
        let item = entry.item;
        let expected = (entry.start, entry.end);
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
        for group in &entry.directories {
            groups.entry(group.to_owned()).or_default()[status] += 1;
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
        std::fs::write(path,serde_json::to_vec(&json!({"SourceCommit":source.source_commit,"Groups":groups,"Missing":missing,"Mismatched":mismatched})).unwrap()).unwrap();
    }
}
