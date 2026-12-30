//! Test-only private actual original A122 receipt consumer.
//! This proves only the fixed original generated-owner default status.
//! No native runtime, eligibility, book import, or gameplay assertion.
use dof100_native_host::{
    auth_http::{HostClock, SystemHostClock},
    journey::service_day,
};
use serde_json::Value;
use std::{fs, io::Read, path::Path};

pub fn original_default_digest(private: &Path, head: &str, day: i32) -> String {
    let temporary = std::env::var("RUNNER_TEMP").expect("same-run temporary root");
    let root = Path::new(&temporary);
    let parent = private.parent().expect("private combined source fixture");
    let suffix = parent
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|n| n.strip_prefix("world-tree-combined-"))
        .expect("generated private source directory");
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && parent.parent() == Some(root)
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
            && private.file_name().and_then(|v| v.to_str()) == Some("world-tree-panel-fixture")
    );
    assert!(head.len() == 40 && head.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')));
    let path = private.join("world-tree-panel-receipt.json");
    assert!(
        fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_dir())
            && fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_dir())
            && fs::symlink_metadata(private).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(&path).is_ok_and(|p| p == path)
    );
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(meta.file_type().is_file() && meta.len() <= 2048);
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .unwrap()
        .take(2049)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 2048);
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt.as_object().unwrap().len(), 9);
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["RustCommit"], head);
    assert_eq!(receipt["Day"], day);
    assert_eq!(receipt["Opcode"], 2163);
    assert_eq!(receipt["Bytes"], 238);
    assert_eq!(receipt["Absent"], 2);
    assert_eq!(receipt["NoPlayerWrite"], true);
    assert_eq!(receipt["NoActiveLoginOrGameplayOrClaim"], true);
    let hashes = receipt["ActualDigests"].as_array().unwrap();
    assert_eq!(hashes.len(), 1);
    let expected = "4be9668951428368983f9e78c4f352be61634b5aae887a12d0907b31c6d6babf";
    assert!(hashes.iter().all(|hash| hash.as_str() == Some(expected)));
    expected.to_owned()
}

#[test]
#[ignore = "same-run private original receipt only; no native mutation or live entry"]
fn actual_original_world_tree_default_source_receipt_only() {
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let private = std::env::var("A122_NATIVE_PRIVATE").unwrap();
    let head = std::env::var("RUST_COMMIT").unwrap();
    let day = service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap();
    assert_eq!(
        original_default_digest(Path::new(&private), &head, day).len(),
        64
    );
    println!(
        "A122_ORIGINAL_DEFAULT_RECEIPT_CONSUMED actual_source_views=1 native_runtime=false no_write=true"
    );
}
