use dof100_native_host::mailbox_commands::mail_record;
use serde_json::Value;

#[test]
fn actual_fd72_mail_record_defaults_null_ranges_and_byte_arrays() {
    let source: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/mail-record-model.json"
    ))
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    for (index, case) in cases.iter().enumerate() {
        let input: Value = serde_json::from_str(case["Raw"].as_str().unwrap()).unwrap();
        let actual = mail_record::read(&input);
        assert_eq!(
            actual.is_ok(),
            case["Accepted"].as_bool().unwrap(),
            "original typed reader {index}"
        );
        if let Ok(actual) = actual {
            assert_eq!(
                actual, case["Value"],
                "entire original serialized read {index}"
            );
        }
    }
    println!("NATIVE_FD72_MAIL_EXTRACT_MODEL_PASS cases=24 no-mysql=true");
}
