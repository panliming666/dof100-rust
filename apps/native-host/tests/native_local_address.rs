use std::process::{Command, Output};

fn check(args: &[&str], settings: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
        .env_clear()
        .env("DNF100_RELAY_PORT", "1")
        .envs(settings.iter().copied())
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn local_defaults_and_explicit_loopback_validate_without_database_or_listener() {
    for (args, settings) in [
        (&["--check-network-config"][..], &[][..]),
        (
            &["check-network-config"][..],
            &[
                ("DNF100_PUBLIC_ADDRESS", "127.0.0.1"),
                ("DNF100_AUTH_BIND", "127.0.0.1:5052"),
                ("DNF100_GAME_BIND", "[::1]:10019"),
                ("DNF100_ROSTER_SLOTS", "50"),
            ][..],
        ),
    ] {
        let result = check(args, settings);
        assert!(result.status.success());
        assert!(result.stderr.is_empty());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            "Native network configuration: ok (local loopback only; no service started)"
        );
    }
}

#[test]
fn invalid_local_settings_reject_with_fixed_diagnostic() {
    for (key, value) in [
        ("DNF100_PUBLIC_ADDRESS", "127.0.0.2"),
        ("DNF100_PUBLIC_ADDRESS", "0.0.0.0"),
        ("DNF100_PUBLIC_ADDRESS", "192.0.2.1"),
        ("DNF100_PUBLIC_ADDRESS", "::1"),
        ("DNF100_PUBLIC_ADDRESS", ""),
        ("DNF100_AUTH_BIND", "0.0.0.0:5052"),
        ("DNF100_GAME_BIND", "[::]:10019"),
        ("DNF100_GAME_BIND", "synthetic-invalid"),
        ("DNF100_RELAY_PORT", "0"),
        ("DNF100_ROSTER_SLOTS", "51"),
        ("DNF100_ROSTER_SLOTS", "synthetic-invalid"),
    ] {
        let output = check(&["--check-network-config"], &[(key, value)]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap().trim(),
            "Error: \"native network check: invalid local configuration\""
        );
    }
}

#[cfg(unix)]
#[test]
fn malformed_explicit_value_cannot_silently_fall_back_to_default() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
        .env_clear()
        .env("DNF100_RELAY_PORT", "1")
        .env("DNF100_PUBLIC_ADDRESS", OsString::from_vec(vec![0xff]))
        .arg("--check-network-config")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim(),
        "Error: \"native network check: invalid local configuration\""
    );
}

#[cfg(unix)]
#[test]
fn non_unicode_argument_has_fixed_diagnostic_before_command_dispatch() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let invalid = OsString::from_vec(vec![0xff, b'x']);
    for args in [
        vec![invalid.clone()],
        vec![OsString::from("--help"), invalid.clone()],
        vec![OsString::from("--check-network-config"), invalid.clone()],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .env_clear()
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            output.stderr,
            b"Error: \"use --help for native host configuration\"\n"
        );
    }
}
