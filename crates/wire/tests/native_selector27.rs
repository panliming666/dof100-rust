use dof100_wire::{
    MessageKey, NATIVE_SELECTOR15_REPLY_KEY, NATIVE_SELECTOR27_KEY, NativeSelector15ReplyShape,
    NativeSelector15Request, NativeSelector27ExcludedShape, WireError,
};

fn observed_ack() -> NativeSelector15ReplyShape<'static> {
    let request = NativeSelector15Request::decode(&[]).unwrap();
    NativeSelector15ReplyShape::decode(request, NATIVE_SELECTOR15_REPLY_KEY, &[1, 1, 0]).unwrap()
}

#[test]
fn ordinary_level_two_selector_source_exclusion_matches_observed_length() {
    // Actual job9 story3145 Lv2 oracle saw C15 success and N27 len47.
    // The original GriefSelectorAsync low-level branch returns exactly new byte[47].
    // These bytes are source-derived, not a captured client frame.
    let body = [0; 47];
    let shape = NativeSelector27ExcludedShape::decode(
        observed_ack(),
        Some(2),
        NATIVE_SELECTOR27_KEY,
        &body,
    )
    .unwrap();
    assert_eq!(shape.raw(), &body);
    for level in [1, 89] {
        assert!(
            NativeSelector27ExcludedShape::decode(
                observed_ack(),
                Some(level),
                NATIVE_SELECTOR27_KEY,
                &body,
            )
            .is_ok()
        );
    }
}

#[test]
fn unknown_or_high_level_is_never_interpreted_as_excluded() {
    for level in [None, Some(0), Some(90), Some(100), Some(255)] {
        assert_eq!(
            NativeSelector27ExcludedShape::decode(
                observed_ack(),
                level,
                NATIVE_SELECTOR27_KEY,
                &[0; 47],
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
}

#[test]
fn wrong_message_length_or_nonzero_page_is_not_the_exclusion_shape() {
    for key in [
        MessageKey {
            class: 1,
            opcode: 27,
        },
        MessageKey {
            class: 0,
            opcode: 1286,
        },
    ] {
        assert_eq!(
            NativeSelector27ExcludedShape::decode(observed_ack(), Some(2), key, &[0; 47]),
            Err(WireError::UnsupportedMessage)
        );
    }
    for body in [&[][..], &[0; 46][..], &[0; 48][..]] {
        assert_eq!(
            NativeSelector27ExcludedShape::decode(
                observed_ack(),
                Some(2),
                NATIVE_SELECTOR27_KEY,
                body,
            ),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut nonzero = [0; 47];
    for index in 0..nonzero.len() {
        nonzero[index] = 1;
        assert_eq!(
            NativeSelector27ExcludedShape::decode(
                observed_ack(),
                Some(2),
                NATIVE_SELECTOR27_KEY,
                &nonzero,
            ),
            Err(WireError::InvalidBodyValue)
        );
        nonzero[index] = 0;
    }
}
