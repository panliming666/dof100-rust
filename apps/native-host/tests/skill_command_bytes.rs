use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::skill_edit::decode_command_bytes;
use serde_json::Value;

#[test]
#[ignore = "actual original c1 SkillCommands getter; no MySQL"]
fn actual_csharp_command_byte_array_reader_boundaries() {
    let input = std::fs::read(std::env::var("CSHARP_SKILL_COMMAND_BYTES_JSON").unwrap()).unwrap();
    assert!(input.len() <= 1_048_576);
    let source: Value = serde_json::from_slice(&input).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(
        source["Scope"],
        "original-SkillCommands-pure-byte-array-reader"
    );
    let checks = source["Checks"].as_array().unwrap();
    assert_eq!(checks.len(), 26);
    let mut accepted = 0;
    for (index, case) in checks.iter().enumerate() {
        let actual = decode_command_bytes(case["Input"].as_str().unwrap());
        assert_eq!(
            actual.is_ok(),
            case["Accepted"].as_bool().unwrap(),
            "reader case index={index}"
        );
        if case["Accepted"] == true {
            let expected = STANDARD.decode(case["Decoded"].as_str().unwrap()).unwrap();
            assert_eq!(actual.unwrap(), expected, "reader bytes index={index}");
            accepted += 1;
        }
    }
    assert_eq!(accepted, 9);
    println!(
        "NATIVE_SKILL_COMMAND_BYTES_GETTER_PASS cases=26 accepted=9 ascii-four-only=true strict-padding=true no-mysql=true"
    );
}
