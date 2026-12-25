use dof100_wire::{
    CLIENT_HEADER_LENGTH, MAX_FRAME_LENGTH, MessageKey, NATIVE_SELECTOR15_REPLY_KEY,
    NativeSelector15ReplyShape, NativeSelector15Request, WireError,
};

#[test]
fn original_3145_selector_source_layout_matches_real_handler_observation() {
    // C# job9 oracle run51739917156: empty C15, ack-enter-dungeon15 len3,
    // then dynamic N27 len47. ACK bytes come from the source handler, not a raw capture.
    let request = NativeSelector15Request::decode(&[]).unwrap();
    let body = [1, 1, 0];
    let reply =
        NativeSelector15ReplyShape::decode(request, NATIVE_SELECTOR15_REPLY_KEY, &body).unwrap();
    assert_eq!(reply.raw(), &body);
    assert_eq!(NATIVE_SELECTOR15_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_SELECTOR15_REPLY_KEY.opcode, 15);
}

#[test]
fn opaque_selector_input_is_retained_but_not_interpreted_as_observed_ordinary_reply() {
    let opaque = [0xff, 0x00, 0x7e];
    let request = NativeSelector15Request::decode(&opaque).unwrap();
    assert_eq!(request.uninterpreted_body(), &opaque);
    assert_eq!(
        NativeSelector15ReplyShape::decode(request, NATIVE_SELECTOR15_REPLY_KEY, &[1, 1, 0]),
        Err(WireError::InvalidBodyValue)
    );
    let too_large = vec![0; MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH + 1];
    assert_eq!(
        NativeSelector15Request::decode(&too_large),
        Err(WireError::FrameTooLarge)
    );
}

#[test]
fn ordinary_selector_reply_does_not_accept_different_class_opcode_or_payload() {
    let request = NativeSelector15Request::decode(&[]).unwrap();
    for key in [
        MessageKey {
            class: 0,
            opcode: 15,
        },
        MessageKey {
            class: 1,
            opcode: 27,
        },
    ] {
        assert_eq!(
            NativeSelector15ReplyShape::decode(request, key, &[1, 1, 0]),
            Err(WireError::UnsupportedMessage)
        );
    }
    for body in [&[][..], &[1, 1][..], &[1, 1, 0, 0][..]] {
        assert_eq!(
            NativeSelector15ReplyShape::decode(request, NATIVE_SELECTOR15_REPLY_KEY, body),
            Err(WireError::InvalidBodyLength)
        );
    }
    for body in [[0, 20, 0], [1, 0, 0], [1, 1, 1]] {
        assert_eq!(
            NativeSelector15ReplyShape::decode(request, NATIVE_SELECTOR15_REPLY_KEY, &body),
            Err(WireError::InvalidBodyValue)
        );
    }
}
