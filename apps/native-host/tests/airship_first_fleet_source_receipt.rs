//! Same-run source-only A103/A142 private invariant receipt.
//! Source #607 original actual membership and full own packet consistency,
//! not exact independently random coordinate comparison or source state import.
use dof100_native_host::{
    auth_http::{HostClock, SystemHostClock},
    journey::service_day,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::{fs, io::Read, path::Path};

pub const FIXED_BODY_DIGEST: &str =
    "7afcfea0cbee46cc028b5a45ed3807b11193f1cb00c6142520288a61c1310028";
pub struct OriginalFleetInvariant {
    pub market: i32,
    pub anchor_day: i32,
}
/// Private actual source receipt only, no raw random location/state/identity.
/// The caller must compare anchor_day to the independently validated actual
/// native operator configuration's source market anchor before accepting it.
pub fn original_fleet_invariant(private: &Path, head: &str, day: i32) -> OriginalFleetInvariant {
    let temporary = std::env::var("RUNNER_TEMP").expect("same-run temporary root");
    let root = Path::new(&temporary);
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|n| n.strip_prefix("airship-default-login-"))
        .expect("generated private source directory");
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root)
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(head.len() == 40 && head.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')));
    let path = private.join("airship-default-login-receipt.json");
    assert!(
        fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(root).is_ok_and(|p| p == root)
            && fs::symlink_metadata(private)
                .is_ok_and(|m| m.file_type().is_dir() && m.permissions().mode() & 0o777 == 0o700)
            && fs::canonicalize(private).is_ok_and(|p| p == private)
            && fs::canonicalize(&path).is_ok_and(|p| p == path)
    );
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(
        meta.file_type().is_file()
            && meta.len() > 0
            && meta.len() <= 2048
            && meta.nlink() == 1
            && meta.permissions().mode() & 0o777 == 0o600
    );
    let file = fs::File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(
        opened.is_file()
            && opened.nlink() == 1
            && opened.ino() == meta.ino()
            && opened.dev() == meta.dev()
            && opened.len() == meta.len()
            && opened.permissions().mode() & 0o777 == 0o600
    );
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(2049).read_to_end(&mut bytes).unwrap();
    let expected_sha = std::env::var("A103_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(
        bytes.len() == meta.len() as usize
            && bytes.len() <= 2048
            && expected_sha.len() == 64
            && expected_sha
                .bytes()
                .all(|v| matches!(v, b'0'..=b'9'|b'a'..=b'f'))
            && format!("{:x}", Sha256::digest(&bytes)) == expected_sha
            && fs::canonicalize(&path).is_ok_and(|p| p == path)
    );
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt.as_object().unwrap().len(), 14);
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["RustCommit"], head);
    assert_eq!(receipt["Day"], day);
    assert_eq!(receipt["Opcode"], 2072);
    assert_eq!(receipt["Bytes"], 0x2139);
    let anchor_day = i32::try_from(receipt["AnchorDay"].as_i64().unwrap()).unwrap();
    assert!(anchor_day > 0 && anchor_day <= day);
    let market = i32::try_from(receipt["Market"].as_i64().unwrap()).unwrap();
    assert_eq!(market, (day - anchor_day).rem_euclid(49));
    assert_eq!(receipt["BoxSiteMembership"], 10);
    assert_eq!(receipt["TreasureSiteMembership"], 3);
    assert_eq!(receipt["FullSameDayEqual"], true);
    assert_eq!(receipt["OneDocumentDelta"], 1);
    assert_eq!(receipt["PhysicalOtherEqual"], true);
    assert_eq!(receipt["NoCollectSailTradeClaimReward"], true);
    let digests = receipt["ActualInvariantDigests"].as_array().unwrap();
    assert_eq!(digests.len(), 4);
    assert!(
        digests
            .iter()
            .all(|v| v.as_str() == Some(FIXED_BODY_DIGEST))
    );
    OriginalFleetInvariant { market, anchor_day }
}
/// Independently generated native actual packet, no comparison of random
/// positions across different owners/engines. The actual native test must
/// additionally prove exact source membership, own persisted site/packet
/// coordinates, full same-day no redraw, and correct durable document delta.
pub fn compare_fixed_body(
    raw: &[u8],
    source: &OriginalFleetInvariant,
    actual_native_anchor_day: i32,
) {
    assert_eq!(source.anchor_day, actual_native_anchor_day);
    assert_eq!(raw.len(), 0x2139);
    assert_eq!(
        i32::from_le_bytes(raw[..4].try_into().unwrap()),
        source.market
    );
    let mut bytes = raw.to_vec();
    bytes[..4].fill(0);
    for n in 0..10 {
        bytes[0x2050 + 17 * n..0x2050 + 17 * n + 16].fill(0);
    }
    for n in 0..3 {
        bytes[0x20fa + 21 * n..0x20fa + 21 * n + 16].fill(0);
    }
    assert_eq!(format!("{:x}", Sha256::digest(bytes)), FIXED_BODY_DIGEST);
}
#[test]
#[ignore = "same-run generated isolated original receipt only; no native entry"]
fn actual_original_first_fleet_invariant_receipt_only() {
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let private = std::env::var("A103_SOURCE_PRIVATE").unwrap();
    let head = std::env::var("RUST_COMMIT").unwrap();
    let day = service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap();
    let source = original_fleet_invariant(Path::new(&private), &head, day);
    assert!((0..49).contains(&source.market));
    println!(
        "A103_ORIGINAL_FLEET_INVARIANT_RECEIPT_CONSUMED actual_source_views=4 membership10_3=true native_runtime=false no_raw_locations=true"
    );
}
