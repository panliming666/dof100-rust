use std::{
    ffi::OsStr,
    process::{Command, Output},
};

fn run(args: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .args(args)
        .output()
        .expect("run the actual CLI binary")
}

fn assert_usage(output: Output) {
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, b"unsupported arguments; use --help\n");
}

#[test]
fn invalid_and_conflicting_arguments_use_the_existing_usage_exit() {
    for args in [
        vec!["--unknown"],
        vec!["--help", "--self-test"],
        vec!["--self-test", "--self-test"],
        vec!["--version", "--fatigue-self-test"],
        vec![""],
    ] {
        let native = args.into_iter().map(OsStr::new).collect::<Vec<_>>();
        assert_usage(run(&native));
    }
}

#[cfg(unix)]
#[test]
fn non_unicode_arguments_are_usage_errors_not_panics() {
    use std::os::unix::ffi::OsStrExt;
    let invalid = OsStr::from_bytes(b"--\xff");
    assert_usage(run(&[invalid]));
    assert_usage(run(&[OsStr::new("--self-test"), invalid]));
}

#[test]
fn six_self_tests_keep_their_real_success_diagnostics() {
    for (flag, marker) in [
        ("--self-test", "SELF_TEST_PASS"),
        ("--inventory-self-test", "INVENTORY_SELF_TEST_PASS"),
        ("--purchase-self-test", "PURCHASE_SELF_TEST_PASS"),
        ("--service-self-test", "SERVICE_SELF_TEST_PASS"),
        ("--quest-self-test", "QUEST_SELF_TEST_PASS"),
        ("--fatigue-self-test", "FATIGUE_SELF_TEST_PASS"),
    ] {
        let output = run(&[OsStr::new(flag)]);
        assert_eq!(output.status.code(), Some(0), "{flag}: {output:?}");
        assert!(output.stderr.is_empty());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(marker), "{flag}: {text}");
        assert!(text.trim_end().ends_with("backend=memory network=disabled"));
    }
}

#[test]
fn version_help_and_no_arguments_remain_successful() {
    let version = run(&[OsStr::new("--version")]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(version.stdout).unwrap(),
        format!("dof100-server {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(version.stderr.is_empty());
    for args in [vec![], vec![OsStr::new("-h")], vec![OsStr::new("--help")]] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .starts_with("dof100-server: foundation only.")
        );
    }
}
