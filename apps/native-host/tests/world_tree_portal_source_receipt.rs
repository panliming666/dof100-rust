//! A136 detached source-only receipt and pure native visibility comparator.
//! No route registration, runtime config, operator change, native owner
//! admission, transport, database mutation, or special town access.
use dof100_native_host::{
    auth_http::{HostClock, SystemHostClock},
    journey::service_day,
    journey_schedule::JourneySchedule,
    live_activity_schedule::visibility_body,
};
use flate2::read::ZlibDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const PORTAL: u16 = 10003;

#[derive(Clone, Copy, PartialEq, Eq)]
enum IsolatedProfile {
    FactoryClosed,
    PortalOnlyEnabled,
    PortalOnlyMasterClosed,
}
fn native_visibility(profile: IsolatedProfile) -> Vec<u8> {
    // Reuse the existing verified native closed encoding. The only new
    // candidate projection is one final public metadata row for the
    // original isolated portal profile. This test is NOT live visibility.
    let encoded = visibility_body(&JourneySchedule::default()).unwrap();
    let mut raw = Vec::new();
    ZlibDecoder::new(encoded.as_slice())
        .take(79)
        .read_to_end(&mut raw)
        .unwrap();
    assert_eq!(raw.len(), 63);
    assert_eq!(raw[..2], 4u16.to_le_bytes());
    for (index, id) in [414u16, 462, 482, 2449].into_iter().enumerate() {
        let start = 2 + 15 * index;
        assert_eq!(raw[start..start + 2], id.to_le_bytes());
        assert_eq!(raw[start + 2], 1);
        assert_eq!(raw[start + 3..start + 15], [0; 12]);
    }
    assert_eq!(raw.pop(), Some(0));
    if profile == IsolatedProfile::PortalOnlyEnabled {
        raw[..2].copy_from_slice(&5u16.to_le_bytes());
        raw.extend(PORTAL.to_le_bytes());
        raw.push(1);
        raw.extend([0; 12]);
    }
    raw.push(0);
    raw
}

// Source LastActivityDisplay compares decoded bytes, not configuration
// revision. A genuine ready/current-owner closed selection provided the
// baseline in #586. Only simulate comparisons, never create that owner.
fn projection_pulses(profiles: &[IsolatedProfile]) -> Vec<Option<Vec<u8>>> {
    let mut last = native_visibility(IsolatedProfile::FactoryClosed);
    profiles
        .iter()
        .map(|profile| {
            let next = native_visibility(*profile);
            if next == last {
                None
            } else {
                last = next.clone();
                Some(next)
            }
        })
        .collect()
}

const PULSES: [IsolatedProfile; 7] = [
    IsolatedProfile::FactoryClosed,
    IsolatedProfile::PortalOnlyEnabled,
    IsolatedProfile::PortalOnlyEnabled,
    IsolatedProfile::PortalOnlyMasterClosed,
    IsolatedProfile::PortalOnlyEnabled,
    IsolatedProfile::PortalOnlyEnabled,
    IsolatedProfile::PortalOnlyMasterClosed,
];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Receipt {
    source_commit: String,
    rust_commit: String,
    day: i32,
    portal: u16,
    actual_pulses: Vec<Option<String>>,
    factory_closed_ready: bool,
    operator_updates: u16,
    no_player_write: bool,
    ordinary_location_unchanged: bool,
    no_town_entry_task_reward: bool,
}

fn hex_body(value: &str) -> Vec<u8> {
    assert!(matches!(value.len(), 126 | 156));
    assert!(
        value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
    );
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn compare_receipt(receipt: Receipt, head: &str, day: i32) -> Vec<Option<Vec<u8>>> {
    assert_eq!(receipt.source_commit, SOURCE);
    assert!(head.len() == 40 && head.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')));
    assert_eq!(receipt.rust_commit, head);
    assert!(day > 0);
    assert_eq!(receipt.day, day);
    assert_eq!(receipt.portal, PORTAL);
    assert!(
        receipt.factory_closed_ready
            && receipt.no_player_write
            && receipt.ordinary_location_unchanged
            && receipt.no_town_entry_task_reward
    );
    assert_eq!(receipt.operator_updates, 4);
    assert_eq!(receipt.actual_pulses.len(), 7);
    let actual: Vec<_> = receipt
        .actual_pulses
        .iter()
        .map(|body| body.as_deref().map(hex_body))
        .collect();
    assert_eq!(actual, projection_pulses(&PULSES));
    actual
}

#[test]
fn detached_default_portal_projector_is_exact_and_suppresses_unchanged_visibility() {
    let closed = native_visibility(IsolatedProfile::FactoryClosed);
    let active = native_visibility(IsolatedProfile::PortalOnlyEnabled);
    assert_eq!(closed.len(), 63);
    assert_eq!(active.len(), 78);
    assert_eq!(active[2..62], closed[2..62]);
    assert_eq!(active[62..64], PORTAL.to_le_bytes());
    assert_eq!(active[64], 1);
    assert_eq!(active[65..78], [0; 13]);
    assert_eq!(
        native_visibility(IsolatedProfile::PortalOnlyMasterClosed),
        closed
    );
    let actual = projection_pulses(&PULSES);
    assert_eq!(
        actual,
        vec![
            None,
            Some(active.clone()),
            None,
            Some(closed.clone()),
            Some(active),
            None,
            Some(closed)
        ]
    );
}

/// Test-only same-run exact original public visibility observations. These
/// bytes are never a role record, eligibility, or runtime authorization.
pub fn actual_portal_pulses() -> Vec<Option<Vec<u8>>> {
    let private = std::path::PathBuf::from(std::env::var("A136_NATIVE_PRIVATE").unwrap());
    let runner = std::path::PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(runner.is_absolute() && runner.canonicalize().unwrap() == runner);
    assert!(
        std::fs::symlink_metadata(&runner)
            .unwrap()
            .file_type()
            .is_dir()
    );
    assert!(private.is_absolute() && private.canonicalize().unwrap() == private);
    assert_eq!(private.parent(), Some(runner.as_path()));
    let suffix = private
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("world-tree-portal-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let dir_meta = std::fs::symlink_metadata(&private).unwrap();
    assert!(dir_meta.file_type().is_dir());
    #[cfg(unix)]
    fn private_mode(meta: &std::fs::Metadata, exact: u32) {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(meta.permissions().mode() & 0o7777, exact);
    }
    #[cfg(not(unix))]
    fn private_mode(_: &std::fs::Metadata, _: u32) {
        panic!("private Unix receipt directory required");
    }
    private_mode(&dir_meta, 0o700);
    let path = private.join(Path::new("world-tree-portal-receipt.json"));
    let meta = std::fs::symlink_metadata(&path).unwrap();
    assert!(meta.file_type().is_file() && meta.len() <= 2048);
    private_mode(&meta, 0o600);
    let file = std::fs::File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(opened.is_file() && opened.len() == meta.len() && opened.len() <= 2048);
    private_mode(&opened, 0o600);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert!(
            meta.nlink() == 1
                && opened.nlink() == 1
                && (meta.dev(), meta.ino()) == (opened.dev(), opened.ino())
        );
    }
    assert!(path.canonicalize().unwrap() == path);
    let mut data = Vec::new();
    file.take(2049).read_to_end(&mut data).unwrap();
    let digest = std::env::var("A136_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(
        data.len() <= 2048
            && digest.len() == 64
            && digest.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
            && format!("{:x}", Sha256::digest(&data)) == digest
    );
    assert_eq!(std::env::var("SOURCE_COMMIT").unwrap(), SOURCE);
    let day = service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap();
    compare_receipt(
        serde_json::from_slice(&data).unwrap(),
        &std::env::var("RUST_COMMIT").unwrap(),
        day,
    )
}

#[test]
#[ignore = "actual same-run private original receipt only; no native current owner or socket"]
fn actual_original_portal_visibility_receipt_only() {
    assert_eq!(actual_portal_pulses().len(), 7);
    println!(
        "ORIGINAL_PORTAL_VISIBILITY_RECEIPT_CONSUMED actual_source_pulses=7 native_detached_only=true no_admission=true"
    );
}
