#![cfg(target_os = "linux")]

use std::{
    fs::{File, OpenOptions},
    process::{Command, Stdio},
};

fn full() -> File {
    OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("open the Linux deterministic failing output device")
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dof100-server"))
}

#[test]
fn successful_cli_commands_report_stdout_failure_without_panicking() {
    for args in [
        &[][..],
        &["--help"][..],
        &["-h"][..],
        &["--version"][..],
        &["--content-stage-check"][..],
    ] {
        let output = cli()
            .args(args)
            .env("DOF100_CONTENT_STAGE", "86")
            .stdout(Stdio::from(full()))
            .output()
            .expect("run the CLI with failing stdout");
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.starts_with("failed to write CLI output: "));
        assert!(!error.contains("panicked"));
    }
}

#[test]
fn unavailable_stderr_does_not_turn_usage_errors_into_panics() {
    for args in [&["--unknown"][..], &["--content-stage-check"][..]] {
        let output = cli()
            .args(args)
            .env("DOF100_CONTENT_STAGE", "invalid")
            .stderr(Stdio::from(full()))
            .output()
            .expect("run the CLI with failing stderr");
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn both_unavailable_outputs_still_return_a_normal_failure_code() {
    let output = cli()
        .arg("--version")
        .stdout(Stdio::from(full()))
        .stderr(Stdio::from(full()))
        .output()
        .expect("run the CLI with both outputs failing");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}
