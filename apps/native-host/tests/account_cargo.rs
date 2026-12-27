use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    account_cargo::{
        account_cargo_body, account_snapshot, attribute_fields, snapshot_body, stamp_fields,
        virtual_row,
    },
    personal_cargo::rows,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[test]
#[ignore = "actual C# account-cargo snapshots and packet publishers; GitHub Actions only"]
fn actual_csharp_account_cargo_snapshot_virtual_and_packets() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let source = &source["Game"]["AccountCargo"];
    assert_eq!(json!(attribute_fields()), source["Attributes"]);
    assert_eq!(json!(stamp_fields()), source["Stamps"]);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let owner: CharacterRecord = serde_json::from_value(case["Owner"].clone()).unwrap();
        let before = owner.clone();
        let globals = case["Globals"].clone();
        let snapshot = account_snapshot(&globals, &owner.account_id).unwrap();
        assert_eq!(
            snapshot, case["Snapshot"],
            "original snapshot {}",
            case["Name"]
        );
        let virtual_owner = virtual_row(&owner, &snapshot).unwrap();
        let source_virtual: CharacterRecord =
            serde_json::from_value(case["Virtual"].clone()).unwrap();
        assert_eq!(
            virtual_owner.state().unwrap(),
            source_virtual.state().unwrap(),
            "virtual attribute mapping {}",
            case["Name"]
        );
        assert_eq!(virtual_owner.id, source_virtual.id);
        assert_eq!(virtual_owner.account_id, source_virtual.account_id);
        assert_eq!(virtual_owner.name, source_virtual.name);
        assert_eq!(
            (
                virtual_owner.slot,
                virtual_owner.level,
                virtual_owner.job,
                virtual_owner.favorite_slot
            ),
            (
                source_virtual.slot,
                source_virtual.level,
                source_virtual.job,
                source_virtual.favorite_slot
            )
        );
        assert_eq!(virtual_owner.other, source_virtual.other);
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            json!(
                rows(&virtual_owner.state().unwrap(), now)
                    .unwrap()
                    .into_iter()
                    .map(|(slot, item, count)| [i64::from(slot), item, count])
                    .collect::<Vec<_>>()
            ),
            case["Rows"],
            "source visible cargo rows {}",
            case["Name"]
        );
        let actual = snapshot_body(&owner, &snapshot, now).unwrap();
        let expected = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        assert_eq!(actual, expected, "original container12 {}", case["Name"]);
        assert_eq!(actual[0], 12);
        let count = u16::from_le_bytes(actual[7..9].try_into().unwrap()) as usize;
        assert_eq!(
            actual.len(),
            9 + 153 * count,
            "container12 has no personal-cargo suffix"
        );
        let account = NativeAccountSnapshot {
            revision: 1,
            globals: globals.clone(),
            account: AccountRecord {
                id: owner.account_id.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![owner.clone()],
        };
        assert_eq!(account_cargo_body(&account, &owner, now).unwrap(), expected);
        let second: CharacterRecord = serde_json::from_value(case["SecondOwner"].clone()).unwrap();
        let source_second: CharacterRecord =
            serde_json::from_value(case["SecondVirtual"].clone()).unwrap();
        assert_eq!(
            virtual_row(&second, &snapshot).unwrap().state().unwrap(),
            source_second.state().unwrap(),
            "second role retains own noncargo attributes {}",
            case["Name"]
        );
        assert_eq!(
            snapshot_body(&second, &snapshot, now).unwrap(),
            STANDARD
                .decode(case["SecondBody"].as_str().unwrap())
                .unwrap()
        );
        assert_eq!(
            expected,
            STANDARD
                .decode(case["SecondBody"].as_str().unwrap())
                .unwrap(),
            "same account shares cargo across distinct role inventories"
        );
        let other = account_snapshot(&globals, "account_cargo_other_owner").unwrap();
        assert_eq!(other, case["OtherSnapshot"]);
        assert_ne!(
            snapshot, other,
            "distinct account records never share a selected snapshot"
        );
        let mut wrong_owner = owner.clone();
        wrong_owner.account_id = "account_cargo_other_owner".to_owned();
        assert!(account_cargo_body(&account, &wrong_owner, now).is_err());
        assert_eq!(
            owner, before,
            "publishing does not mutate stored personal cargo or role"
        );
        assert_eq!(
            globals, case["AfterGlobals"],
            "actual source publishing leaves account cargo untouched"
        );
        assert_eq!(account.globals, globals);
    }
    let capacities = source["CapacityCases"].as_array().unwrap();
    assert_eq!(capacities.len(), 72);
    for case in capacities {
        let owner: CharacterRecord = serde_json::from_value(case["Owner"].clone()).unwrap();
        assert_eq!(
            snapshot_body(&owner, &case["Snapshot"], case["Now"].as_i64().unwrap()).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "source unchecked capacity and gold wire conversions {}",
            case["Snapshot"]
        );
    }
    let failures = source["Failures"].as_array().unwrap();
    assert_eq!(failures.len(), 5);
    for case in failures {
        assert_eq!(case["Rejected"], true);
        assert!(account_snapshot(&case["Globals"], case["Account"].as_str().unwrap()).is_err());
    }
    println!(
        "NATIVE_ACCOUNT_CARGO_CSHARP_PASS profiles=16 capacity-gold=72 malformed=5 virtual=exact packet=exact isolation=owners,roles readonly=preserved"
    );
}
