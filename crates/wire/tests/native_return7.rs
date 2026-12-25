use dof100_wire::{
    MessageKey, NATIVE_RETURN7_REPLY_KEY, NATIVE_SELECTION4_REPLY_KEY, NativeReturn7ReplyShape,
    NativeReturn7Request, NativeSelection4Refusal, NativeSelection4Request, WireError,
};

#[test]
fn actual_normal_return_empty_c7_and_original_local_ack_shape() {
    // NativeJob9StarterDisassemblyOracle 83 PASS run51752406356
    // job159988107667: two actual empty C7 requests, ack-return len5
    // before N2 roster, later sibling selection worked. NativeSingleAccount
    // active-role test run51755394203 job159997859096 51 PASS also
    // confirmed real C7 release and switch/race cleanup. Exact body below
    // follows original AckU32(0) and source/log length, not captured raw hex.
    let request = NativeReturn7Request::decode(&[]).unwrap();
    assert!(request.uninterpreted_body().is_empty());
    let candidate = [1, 0, 0, 0, 0];
    let result =
        NativeReturn7ReplyShape::decode(request, NATIVE_RETURN7_REPLY_KEY, &candidate).unwrap();
    assert_eq!(result.raw(), &candidate);
    assert_eq!(NATIVE_RETURN7_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_RETURN7_REPLY_KEY.opcode, 7);
}

#[test]
fn new_actual_busy_account_c4_reuses_existing_failure20_not_new_error_code() {
    // Real C# NativeSingleAccountActiveRoleMySqlRegression source fixture
    // blob3291c01d, actual51 assertions run51755394203. Denied4 used actual
    // class1/op4 body SequenceEqual(Packets.Fail(20)), same-account second
    // C4/repeat/race rejection with no SQL/state mutation. This verifies
    // original wire bytes, not a mapping of arbitrary host errors.
    let ordered_index = NativeSelection4Request::decode(&[1, 0]).unwrap();
    assert_eq!(ordered_index.roster_index(), 1);
    assert_eq!(NATIVE_SELECTION4_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_SELECTION4_REPLY_KEY.opcode, 4);
    assert_eq!(
        NativeSelection4Refusal::Rejected20.encode_body(),
        [0, 20, 0]
    );
    assert_eq!(
        NativeSelection4Refusal::Unconfirmed1.encode_body(),
        [0, 1, 0]
    );
}

#[test]
fn unknown_return_payload_or_nonlocal_reply_not_treated_as_success() {
    let raw = [0xab, 0x12];
    let opaque = NativeReturn7Request::decode(&raw).unwrap();
    assert_eq!(opaque.uninterpreted_body(), &raw);
    assert_eq!(
        NativeReturn7ReplyShape::decode(opaque, NATIVE_RETURN7_REPLY_KEY, &[1, 0, 0, 0, 0]),
        Err(WireError::InvalidBodyValue)
    );
    let request = NativeReturn7Request::decode(&[]).unwrap();
    for body in [&[1][..], &[0, 20, 0][..], &[1, 0, 0, 0, 0, 0][..]] {
        assert_eq!(
            NativeReturn7ReplyShape::decode(request, NATIVE_RETURN7_REPLY_KEY, body),
            Err(WireError::InvalidBodyLength)
        );
    }
    for bad in [[0, 0, 0, 0, 0], [1, 8, 0, 0, 0]] {
        assert_eq!(
            NativeReturn7ReplyShape::decode(request, NATIVE_RETURN7_REPLY_KEY, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        NativeReturn7ReplyShape::decode(
            request,
            MessageKey {
                class: 0,
                opcode: 7
            },
            &[1, 0, 0, 0, 0],
        ),
        Err(WireError::UnsupportedMessage)
    );
}
