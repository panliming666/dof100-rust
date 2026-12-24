use std::process::Command;

#[test]
fn self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "SELF_TEST_PASS revision=1 gold=75 backend=memory network=disabled"
    );
}

#[test]
fn unsupported_arguments_do_not_start_a_server() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--listen")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn inventory_self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--inventory-self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "INVENTORY_SELF_TEST_PASS revision=1 slots=2 items=7 gold=0 backend=memory network=disabled"
    );
}

#[test]
fn purchase_self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--purchase-self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "PURCHASE_SELF_TEST_PASS revision=1 spent=35 gold=65 items=7 backend=memory network=disabled"
    );
}

#[test]
fn service_self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--service-self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "SERVICE_SELF_TEST_PASS revision=1 gold=30 items=4 backend=memory network=disabled"
    );
}

#[test]
fn quest_self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--quest-self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "QUEST_SELF_TEST_PASS revision=2 gold=5 items=2 backend=memory network=disabled"
    );
}

#[test]
fn fatigue_self_test_entry_point_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_dof100-server"))
        .arg("--fatigue-self-test")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "FATIGUE_SELF_TEST_PASS revision=1 remaining=155 used=1 limit=156 backend=memory network=disabled"
    );
}
