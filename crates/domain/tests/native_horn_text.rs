//! Detached source text rules; no session, message delivery or item operation.
use dof100_domain::native_encoded_name::{
    NativeEncodedNameError, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};

#[test]
fn original_horn_text_normalization_boundaries() {
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let cases = [
        ("a%b".to_owned(), Some("a b".to_owned())),
        ("".to_owned(), None),
        ("% \u{3000}".to_owned(), None),
        ("\u{00a0}".to_owned(), None),
        ("a\n".to_owned(), None),
        ("a\u{007f}".to_owned(), None),
        ("a".repeat(254), Some("a".repeat(254))),
        ("a".repeat(255), None),
        ("中".repeat(254), Some("中".repeat(254))),
        ("中".repeat(255), None),
        ("\u{10000}".repeat(127), Some("\u{10000}".repeat(127))),
        (format!("{}a", "\u{10000}".repeat(127)), None),
        (
            format!("{}abc", "\u{1e00}".repeat(127)),
            Some(format!("{}abc", "\u{1e00}".repeat(127))),
        ),
        (format!("{}abcd", "\u{1e00}".repeat(127)), None),
    ];
    assert_eq!(codec.encode_text("\u{1e00}").unwrap().len(), 4);
    assert_eq!(codec.encode_text("中").unwrap().len(), 2);
    for (input, expected) in cases {
        assert_eq!(codec.normalize_horn_text(&input).ok(), expected);
    }
    assert_eq!(
        codec.normalize_horn_text("%"),
        Err(NativeEncodedNameError::Blank)
    );
}
