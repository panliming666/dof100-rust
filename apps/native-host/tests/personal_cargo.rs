use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    personal_cargo::{cargo_capacity, core_row, personal_cargo_body, rows},
    store::CharacterRecord,
};
use serde_json::Value;

#[test]
#[ignore = "actual pinned C# personal cargo oracle; GitHub Actions only"]
fn actual_csharp_personal_cargo_capacity_rows_and_attributes() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cargo = &source["Game"]["PersonalCargo"];
    let cases = cargo["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let state = row.state().unwrap();
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            u64::from(cargo_capacity(&state)),
            case["Capacity"].as_u64().unwrap(),
            "original capacity {}",
            case["Name"]
        );
        let actual = rows(&state, now)
            .unwrap()
            .into_iter()
            .map(|(slot, item, count)| [i64::from(slot), item, count])
            .collect::<Vec<_>>();
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            case["Rows"],
            "original stored triples {}",
            case["Name"]
        );
        assert_eq!(
            personal_cargo_body(&row, now).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "original complete personal cargo {}",
            case["Name"]
        );
    }
    let capacities = cargo["CapacityCases"].as_array().unwrap();
    assert_eq!(capacities.len(), 28);
    for case in capacities {
        assert_eq!(
            u64::from(cargo_capacity(&case["State"])),
            case["Capacity"].as_u64().unwrap(),
            "original malformed/boundary stage {}",
            case["State"]
        );
    }
    let cores = cargo["CoreCases"].as_array().unwrap();
    assert_eq!(cores.len(), 8);
    for case in cores {
        assert_eq!(
            core_row(
                &case["State"],
                case["Slot"].as_i64().unwrap() as i32,
                case["Item"].as_i64().unwrap(),
                case["Count"].as_i64().unwrap()
            )
            .unwrap()
            .as_slice(),
            STANDARD.decode(case["Core"].as_str().unwrap()).unwrap(),
            "original clamping and raw key {}",
            case["Slot"]
        );
    }
    let errors = cargo["ErrorCases"].as_array().unwrap();
    assert_eq!(errors.len(), 3);
    for case in errors {
        assert!(
            rows(&case["State"], 1798300000).is_err(),
            "original invalid triple must remain rejected: {}",
            case["Error"]
        );
    }
    println!(
        "NATIVE_PERSONAL_CARGO_CSHARP_PASS profiles=16 capacities=28 cores=8 errors=3 rows=preserved attributes=canonical period=actual growth=preserved"
    );
}
