#![cfg(unix)]
use fs2::FileExt;
use std::{
    fs::{self, DirBuilder, OpenOptions},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).unwrap();
        let suffix: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let path = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("native-runtime-{suffix}"));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(path: Option<&Path>, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
    command.env_clear().args(args);
    if let Some(path) = path {
        command.env("DNF100_RUNTIME_DIR", path);
    }
    command.output().unwrap()
}

fn assert_status(path: Option<&Path>, args: &[&str], expected: &str) {
    let output = run(path, args);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("Native runtime status: {expected}")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn runtime_ownership_is_local_read_only_and_released() {
    let dir = TempDir::new();
    let lock = dir.0.join("dof100-native-host.lock");
    assert_status(None, &["--status"], "not configured (unknown)");
    assert_status(Some(&dir.0), &["status"], "not held (no lock file)");
    assert!(!lock.exists());

    // The host obtains ownership before database startup; deliberately no
    // database environment or listener is configured.
    let failed_start = run(Some(&dir.0), &[]);
    assert!(!failed_start.status.success());
    assert!(lock.is_file());
    assert_eq!(fs::metadata(&lock).unwrap().len(), 0);
    assert_status(Some(&dir.0), &["--status"], "not held");

    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock)
        .unwrap();
    FileExt::try_lock_exclusive(&file).unwrap();
    assert_status(Some(&dir.0), &["--status"], "held (not a readiness check)");
    let rejected_start = run(Some(&dir.0), &[]);
    assert!(!rejected_start.status.success());
    assert!(
        String::from_utf8(rejected_start.stderr)
            .unwrap()
            .contains("native runtime lock: already held")
    );
    drop(file);
    assert_status(Some(&dir.0), &["status"], "not held");
    assert_eq!(fs::metadata(&lock).unwrap().len(), 0);
}

#[test]
fn rejects_nonprivate_or_unexpected_lock_paths_without_modifying_them() {
    let dir = TempDir::new();
    let lock = dir.0.join("dof100-native-host.lock");
    let unrelated = dir.0.join("unrelated");
    let sentinel = b"synthetic sentinel";
    fs::write(&unrelated, sentinel).unwrap();
    symlink(&unrelated, &lock).unwrap();
    for args in [&["--status"][..], &[]] {
        assert!(!run(Some(&dir.0), args).status.success());
    }
    assert_eq!(fs::read(&unrelated).unwrap(), sentinel);
    fs::remove_file(&lock).unwrap();
    fs::hard_link(&unrelated, &lock).unwrap();
    assert!(!run(Some(&dir.0), &["--status"]).status.success());
    assert_eq!(fs::read(&unrelated).unwrap(), sentinel);
    fs::remove_file(&lock).unwrap();

    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&lock)
        .unwrap();
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!run(Some(&dir.0), &["--status"]).status.success());
    assert!(
        !run(Some(Path::new("relative")), &["--status"])
            .status
            .success()
    );
    assert_eq!(fs::metadata(&lock).unwrap().len(), 0);
}
