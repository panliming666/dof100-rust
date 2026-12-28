use std::process::{Command, Output};

fn check(args: &[&str], settings: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
        .env_clear()
        .env("DNF100_DATABASE", "synthetic_local")
        .envs(settings.iter().copied())
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn local_target_can_be_checked_without_credentials_or_connection() {
    for (args, settings) in [
        (&["--check-storage-config"][..], &[][..]),
        (
            &["check-storage-config"][..],
            &[("DNF100_DB_ADDRESS", "[::1]:1")][..],
        ),
    ] {
        let output = check(args, settings);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            "Native storage configuration: ok (local 100 edition MySQL target; no connection)"
        );
    }
}

#[test]
fn invalid_targets_are_rejected_without_disclosing_values() {
    for (key, value) in [
        ("DNF100_DB_ADDRESS", "192.0.2.1:3306"),
        ("DNF100_DB_ADDRESS", "0.0.0.0:3306"),
        ("DNF100_DB_ADDRESS", "127.0.0.1:0"),
        ("DNF100_DB_ADDRESS", "synthetic-invalid"),
        ("DNF100_DB_ADDRESS", ""),
        ("DNF100_DATABASE", ""),
        ("DNF100_DATABASE", "synthetic-invalid"),
    ] {
        let output = check(&["--check-storage-config"], &[(key, value)]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap().trim(),
            "Error: \"native storage check: invalid local target\""
        );
    }
}

#[cfg(unix)]
#[test]
fn malformed_address_is_not_replaced_with_a_default() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    for arg in ["--check-storage-config", "--validate-db", "--preflight"] {
        let output = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .env_clear()
            .env("DNF100_DATABASE", "synthetic_local")
            .env("DNF100_DB_ADDRESS", OsString::from_vec(vec![0xff]))
            .arg(arg)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let expected = match arg {
            "--check-storage-config" => "native storage check: invalid local target",
            "--validate-db" => "native local storage configuration",
            _ => "native preflight: invalid local database configuration",
        };
        assert_eq!(
            String::from_utf8(output.stderr).unwrap().trim(),
            format!("Error: \"{expected}\"")
        );
    }
}

#[test]
fn original_target_and_nonempty_user_guards_remain() {
    use dof100_native_host::store::NativeMysqlConfig;
    let address = "127.0.0.1:1".parse().unwrap();
    assert!(NativeMysqlConfig::validate_local_target(address, "synthetic_local").is_ok());
    assert!(NativeMysqlConfig::validate_local_target(address, "synthetic-invalid").is_err());
    // Empty user remains invalid. No password is needed to exercise that guard.
    assert!(NativeMysqlConfig::local(address, "synthetic_local", "", String::new()).is_err());
}
