use dof100_wire::{NATIVE_FREE_CARD71_REQUEST_OPCODE, NativeFreeCard71Request, WireError};

#[test]
fn original_source_all_free_tile_forms_preserve_exact_input() {
    assert_eq!(NATIVE_FREE_CARD71_REQUEST_OPCODE, 71);
    for tile in 0..4 {
        let short = [tile];
        let explicit = [0, tile];
        for raw in [short.as_slice(), explicit.as_slice()] {
            let parsed = NativeFreeCard71Request::decode(raw).unwrap();
            assert_eq!(parsed.card_index(), tile);
            assert_eq!(parsed.raw(), raw);
        }
    }
}

#[test]
fn source_valid_paid_mode_is_recognized_but_unsupported() {
    for tile in 0..4 {
        assert_eq!(
            NativeFreeCard71Request::decode(&[1, tile]),
            Err(WireError::UnsupportedMessage)
        );
    }
    // Invalid paid-mode tile remains malformed, not a supported paid form.
    assert_eq!(
        NativeFreeCard71Request::decode(&[1, 4]),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn malformed_mode_tile_and_lengths_are_not_free_selections() {
    for tile in 4..=u8::MAX {
        assert_eq!(
            NativeFreeCard71Request::decode(&[tile]),
            Err(WireError::InvalidBodyValue)
        );
        assert_eq!(
            NativeFreeCard71Request::decode(&[0, tile]),
            Err(WireError::InvalidBodyValue)
        );
        assert_eq!(
            NativeFreeCard71Request::decode(&[1, tile]),
            Err(WireError::InvalidBodyValue)
        );
    }
    for mode in 2..=u8::MAX {
        for tile in 0..=u8::MAX {
            assert_eq!(
                NativeFreeCard71Request::decode(&[mode, tile]),
                Err(WireError::InvalidBodyValue)
            );
        }
    }
    for len in [0, 3, 4, 33, 256] {
        assert_eq!(
            NativeFreeCard71Request::decode(&vec![0; len]),
            Err(WireError::InvalidBodyLength)
        );
    }
}
