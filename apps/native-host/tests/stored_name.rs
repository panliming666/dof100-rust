use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{entry_actor, roster, store::CharacterRecord};
use serde_json::Value;

fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

#[test]
#[ignore = "requires fixed fd72 original .NET10 stored-name evidence"]
fn actual_fd72_stored_name_display_and_write_admission() {
    let raw = std::fs::read(std::env::var("CSHARP_STORED_NAME_JSON").unwrap()).unwrap();
    assert!(raw.len() < 1_048_576);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    let prototype: CharacterRecord = serde_json::from_value(source["Prototype"].clone()).unwrap();
    let template = bytes(&source["Template"]);
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut scalar = 0;
    let mut invalid_utf16 = 0;
    for (index, case) in cases.iter().enumerate() {
        let units: Vec<u16> = serde_json::from_value(case["Units"].clone()).unwrap();
        let Ok(name) = String::from_utf16(&units) else {
            // A Rust String does not represent isolated UTF16 surrogates. Keep
            // the actual .NET replacement evidence separate from scalar parity.
            assert_eq!(case["ScalarString"], false);
            assert_eq!(bytes(&case["Bytes"]), [1, 0, 0, 0, 63]);
            invalid_utf16 += 1;
            continue;
        };
        assert_eq!(case["ScalarString"], true);
        let encoded = codec.encode_text(&name).unwrap();
        let mut field = (encoded.len() as u32).to_le_bytes().to_vec();
        field.extend(encoded);
        assert_eq!(field, bytes(&case["Bytes"]), "field case {index}");
        let mut row = prototype.clone();
        row.name = name.clone();
        assert_eq!(
            roster::roster_body(&[row], 50, 0).unwrap(),
            bytes(&case["Roster"]),
            "roster case {index}"
        );
        let actor = entry_actor::stored_actor_name(&template, &name);
        if case["ActorError"].is_null() {
            assert_eq!(actor.unwrap(), bytes(&case["Actor"]), "actor case {index}");
        } else {
            assert_eq!(case["ActorError"], "InvalidDataException");
            assert!(actor.is_err(), "actor case {index}");
        }
        assert_eq!(
            NativeEncodedRoleName::from_decoded(codec, &name).is_ok(),
            case["NewNameAccepted"].as_bool().unwrap(),
            "creation case {index}"
        );
        scalar += 1;
    }
    assert_eq!((scalar, invalid_utf16), (17, 2));
    for template in [Vec::new(), vec![0; 150], {
        let mut value = vec![0; 151];
        value[147..151].copy_from_slice(&129u32.to_le_bytes());
        value
    }] {
        assert!(entry_actor::stored_actor_name(&template, "Valid").is_err());
    }
    println!(
        "NATIVE_STORED_NAME_PURE_PASS source=19 scalar=17 invalid-utf16=2 roster=true actor-bound128=true write-admission12=true"
    );
}
