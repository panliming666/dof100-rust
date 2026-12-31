//! Run the existing binary only to prove the staged startup readiness fence.
//! A wholly generated local config is used. No database settings or listeners.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dof100-stage-startup-test-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str, value: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, value).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_stopped(scratch: &Scratch, config: &Path, reason: &str) {
    for command in ["run", "--preflight"] {
        let output = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .arg(command)
            .env_clear()
            .env("DNF100_STAGE_LAUNCH_CONFIG", config)
            .current_dir(&scratch.0)
            .output()
            .unwrap();
        assert!(!output.status.success(), "staged startup must stop");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(reason), "unexpected stage startup result");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            !stdout.contains("listeners started"),
            "staged startup must not start listeners"
        );
        assert!(
            !stdout.contains("Native startup preflight: ok"),
            "staged startup preflight must not report success"
        );
    }
}

#[test]
fn explicit_staged_config_stops_before_live_runtime_or_database_settings() {
    let scratch = Scratch::new();
    for (name, config) in [
        (
            "stage86.json",
            br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":86,"rules":[]}"#.as_slice(),
        ),
        (
            "stage90.json",
            br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":90,"rules":[]}"#.as_slice(),
        ),
    ] {
        let path = scratch.file(name, config);
        assert_stopped(&scratch, &path, "native staged launch runtime not yet ready");
    }
    let malformed = scratch.file("malformed.json", b"{}");
    assert_stopped(
        &scratch,
        &malformed,
        "native stage launch configuration invalid or unavailable",
    );
    assert_stopped(
        &scratch,
        &scratch.0.join("missing.json"),
        "native stage launch configuration invalid or unavailable",
    );
}
