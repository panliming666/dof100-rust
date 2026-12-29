use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    golden_growth_capsule::{commit_candidate, consume, recognize},
    selection_switch::source_selected_physical,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;

#[test]
#[ignore = "immutable fd72 original successful C44 control from the failure-feedback fixture"]
fn actual_fd72_existing_capsule_success_control_matches_complete_growth_state() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_CAPSULE_FEEDBACK_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "eligible-original-success-control")
        .unwrap();
    assert_eq!(case["Handled"], false);
    let row: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
    let owner = &row.account_id;
    let accounts = case["Before"]["Accounts"].as_array().unwrap();
    let account: AccountRecord = accounts
        .iter()
        .map(|row| serde_json::from_value::<AccountRecord>(row.clone()).unwrap())
        .find(|account| &account.id == owner)
        .unwrap();
    let snapshot = NativeAccountSnapshot {
        revision: case["Before"]["Revision"].as_i64().unwrap(),
        globals: case["Before"]["Globals"].clone(),
        account,
        characters: case["Before"]["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value(row.clone()).unwrap())
            .collect(),
    };
    let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
    let now = case["Now"].as_i64().unwrap();
    let request = recognize(&row, &body, now).unwrap().unwrap();
    let next = consume(&row, &request, now).unwrap().unwrap();
    let next = commit_candidate(&row, &next, now).unwrap();
    let actual = source_selected_physical(&snapshot, &next).unwrap();
    let expected: CharacterRecord = case["After"]["Rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| serde_json::from_value::<CharacterRecord>(row.clone()).unwrap())
        .find(|stored| stored.id == row.id)
        .unwrap();
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "complete growth skills, expert rank, inventory and unrelated fields"
    );
    assert_eq!(
        actual, expected,
        "complete source physical row and raw JSON after one capsule action"
    );
    assert_eq!(actual.level, 95);
    println!("NATIVE_GOLDEN_CAPSULE_EXISTING_CONTROL_PASS cases=1 level=95 source=immutable407");
}
