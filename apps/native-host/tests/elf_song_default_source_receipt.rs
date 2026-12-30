//! Test-only private actual original A115 receipt consumer.
//! This proves only the fixed original generated-owner default status.
//! No native runtime, eligibility, book import, or gameplay assertion.
use dof100_native_host::{
    auth_http::{HostClock, SystemHostClock},
    journey::service_day,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::{fs::File, io::Read, path::Path};

pub fn original_default_digest(private: &Path, head: &str, day: i32) -> String {
    let runner_temp = std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
    assert!(runner_temp.is_absolute() && private.is_absolute());
    assert_eq!(private.parent(), Some(runner_temp.as_path()));
    assert_eq!(
        std::fs::symlink_metadata(private)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    let name = private.file_name().and_then(|name| name.to_str()).unwrap();
    let suffix = name.strip_prefix("elf-song-preview-").unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    for dir in [runner_temp.as_path(), private] {
        let meta = std::fs::symlink_metadata(dir).unwrap();
        assert!(meta.file_type().is_dir());
        assert_eq!(dir.canonicalize().unwrap(), dir);
    }
    assert!(head.len() == 40 && head.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')));
    let path = private.join("elf-song-preview-receipt.json");
    let meta = std::fs::symlink_metadata(&path).unwrap();
    assert!(
        meta.file_type().is_file()
            && meta.len() < 2048
            && meta.nlink() == 1
            && meta.permissions().mode() & 0o777 == 0o600
    );
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut raw = Vec::with_capacity(meta.len() as usize);
    let file = File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(
        opened.is_file()
            && opened.len() < 2048
            && opened.nlink() == 1
            && opened.permissions().mode() & 0o777 == 0o600
            && opened.ino() == meta.ino()
            && opened.dev() == meta.dev()
    );
    file.take(2048).read_to_end(&mut raw).unwrap();
    let sha = std::env::var("A115_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(
        raw.len() < 2048
            && sha.len() == 64
            && sha.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
            && format!("{:x}", Sha256::digest(&raw)) == sha
            && path.canonicalize().unwrap() == path
    );
    let receipt: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(receipt.as_object().unwrap().len(), 9);
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["RustCommit"], head);
    assert_eq!(receipt["Day"], day);
    assert_eq!(receipt["Opcode"], 2149);
    assert_eq!(receipt["Bytes"], 981);
    assert_eq!(receipt["Absent"], 5);
    assert_eq!(receipt["NoPlayerWrite"], true);
    assert_eq!(receipt["NoActiveLoginOrGameplayOrClaim"], true);
    let hashes = receipt["ActualDigests"].as_array().unwrap();
    assert_eq!(hashes.len(), 2);
    let expected = "27f6d81374ed8bc41fd805a34da1d0e8100a39e52f47492668e942f3fce03015";
    assert!(hashes.iter().all(|hash| hash.as_str() == Some(expected)));
    expected.to_owned()
}

#[test]
#[ignore = "same-run private original receipt only; no native mutation or live entry"]
fn actual_original_elf_song_default_source_receipt_only() {
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let private = std::env::var("A115_SOURCE_PRIVATE").unwrap();
    let head = std::env::var("RUST_COMMIT").unwrap();
    let day = service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap();
    assert_eq!(
        original_default_digest(Path::new(&private), &head, day).len(),
        64
    );
    println!(
        "A115_ORIGINAL_DEFAULT_RECEIPT_CONSUMED actual_source_views=2 native_runtime=false no_write=true"
    );
}
