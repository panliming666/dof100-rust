use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const LEGACY: &str = "Native network configuration: ok (local loopback only; no service started)";
const INVALID: &str =
    "Error: \"native network check: invalid or unavailable local channel inventory\"";
static NEXT: AtomicU64 = AtomicU64::new(0);

fn checker() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
    command
        .env_clear()
        .env("DNF100_RELAY_PORT", "1")
        .arg("--check-network-config");
    command
}

struct Fixture {
    dir: PathBuf,
    source: PathBuf,
    selection: PathBuf,
    sha: String,
    source_bytes: Vec<u8>,
    selection_bytes: Vec<u8>,
}

impl Fixture {
    fn new(selected: Value) -> Self {
        let dir = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "dnf100-channel-inventory-test-{}-{serial}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create isolated test directory: {}", error.kind()),
            }
        };
        let source = dir.join("source.json");
        let selection = dir.join("selection.json");
        let source_bytes = serde_json::to_vec(&json!({
            "schema_version": 1,
            "source_commit": COMMIT,
            "identities": [ {"group": 12, "id": 1, "kind": 101}, {"group": 12, "id": 2, "kind": 102} ],
        })).unwrap();
        let sha = format!("{:x}", Sha256::digest(&source_bytes));
        let selection_bytes = serde_json::to_vec(&json!({
            "schema_version": 1,
            "source_commit": COMMIT,
            "source_sha256": sha,
            "identities": selected,
        }))
        .unwrap();
        fs::write(&source, &source_bytes).unwrap();
        fs::write(&selection, &selection_bytes).unwrap();
        Self {
            dir,
            source,
            selection,
            sha,
            source_bytes,
            selection_bytes,
        }
    }

    fn command(&self) -> Command {
        let mut command = checker();
        command
            .env("DNF100_CHANNEL_SOURCE_INVENTORY", &self.source)
            .env("DNF100_CHANNEL_SELECTION", &self.selection)
            .env("DNF100_CHANNEL_SOURCE_COMMIT", COMMIT)
            .env("DNF100_CHANNEL_SOURCE_SHA256", &self.sha);
        command
    }

    fn unchanged(&self) {
        assert_eq!(fs::read(&self.source).unwrap(), self.source_bytes);
        assert_eq!(fs::read(&self.selection).unwrap(), self.selection_bytes);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.source);
        let _ = fs::remove_file(&self.selection);
        let _ = fs::remove_dir(&self.dir);
    }
}

fn denied(output: Output) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(String::from_utf8(output.stderr).unwrap().trim(), INVALID);
}

#[test]
fn omitted_inventory_preserves_exact_legacy_cli() {
    let output = checker().output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), LEGACY);
}

#[test]
fn explicit_valid_inventory_reports_only_dormant_aggregate() {
    let fixture = Fixture::new(json!([{"group":12,"id":1,"kind":101}]));
    let output = fixture.command().output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!(
            "Native channel inventory: validated (1 selected; dormant; no service started)\n{LEGACY}"
        )
    );
    fixture.unchanged();
}

#[test]
fn unknown_and_incomplete_inventory_or_pin_fail_closed_without_writes() {
    let unknown = Fixture::new(json!([{"group":12,"id":1,"kind":102}]));
    denied(unknown.command().output().unwrap());
    unknown.unchanged();
    let known = Fixture::new(json!([{"group":12,"id":1,"kind":101}]));
    denied(
        known
            .command()
            .env_remove("DNF100_CHANNEL_SELECTION")
            .output()
            .unwrap(),
    );
    denied(
        known
            .command()
            .env_remove("DNF100_CHANNEL_SOURCE_COMMIT")
            .output()
            .unwrap(),
    );
    denied(
        known
            .command()
            .env(
                "DNF100_CHANNEL_SOURCE_SHA256",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            )
            .output()
            .unwrap(),
    );
    known.unchanged();
}
