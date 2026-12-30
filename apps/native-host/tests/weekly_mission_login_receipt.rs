//! Private original positive A139 receipt consumer only. This test neither
//! exercises nor claims a native task8 mutation. A later serialized native
//! owner/C4/CAS TCP test must consume the same proof without importing it into
//! the store. No user identity or asset data is present in the receipt.
use dof100_native_host::{
    auth_http::{HostClock, SystemHostClock},
    journey::service_day,
};
use serde_json::Value;
use std::path::Path;

/// Only actual same-run fixed-source stage output accepted. The source
/// optional mode emits the private file after three real N2110 captures,
/// first one-document delta and same-day zero repeat. No fabricated
/// receipts, RPC or other external target involved.
pub fn original_login_panel(private: &Path, head: &str, day: i32) -> Vec<u8> {
    assert!(private.is_absolute() && private.is_dir());
    assert!(head.len() == 40 && head.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')));
    let path = private.join("weekly-login-receipt.json");
    assert!(path.is_file() && path.metadata().unwrap().len() < 4096);
    let receipt: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["RustCommit"], head);
    assert_eq!(receipt["Day"], day);
    assert_eq!(receipt["Week"], (day - 3) / 7);
    assert_eq!(receipt["Task8"], 1);
    assert_eq!(receipt["DocumentDelta"], 1);
    assert_eq!(receipt["PhysicalOtherEqual"], true);
    assert_eq!(receipt["RepeatZero"], true);
    assert_eq!(receipt["RollbackZero"], true);
    assert_eq!(receipt["CloseBeforeReadyEarned"], true);
    assert_eq!(receipt["NoClaimRewardBattle"], true);
    let panels = receipt["ActualPanels"].as_array().unwrap();
    assert_eq!(panels.len(), 3);
    assert!(panels.iter().all(|body| body == &panels[0]));
    let encoded = panels[0].as_str().unwrap();
    assert_eq!(encoded.len(), 450);
    let actual = encoded
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    let mut fixed = [0u8; 225];
    for (offset, id) in [
        (9, 1),
        (21, 2),
        (33, 3),
        (45, 4),
        (57, 5),
        (69, 6),
        (81, 7),
        (93, 8),
    ] {
        fixed[offset] = id;
    }
    fixed[97] = 1;
    assert_eq!(actual, fixed);
    assert_eq!(receipt["ReopenedPanel"], panels[0]);
    fixed[97] = 0;
    let rollback = receipt["RollbackPanel"].as_str().unwrap();
    assert_eq!(rollback.len(), 450);
    assert_eq!(
        rollback.to_ascii_lowercase(),
        fixed
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    actual
}

#[test]
#[ignore = "private actual original receipt only; not native task mutation"]
fn actual_original_weekly_login_receipt_only() {
    let path = std::env::var("A139_NATIVE_PRIVATE").unwrap();
    let head = std::env::var("RUST_COMMIT").unwrap();
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let day = service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap();
    assert_eq!(
        original_login_panel(Path::new(&path), &head, day).len(),
        225
    );
    println!("ORIGINAL_WEEKLY_LOGIN_RECEIPT_CONSUMED native_mutation=false actual_source_views=3");
}
