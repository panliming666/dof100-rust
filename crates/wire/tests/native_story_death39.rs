use dof100_wire::{
    NATIVE_STORY_DEATH39_BYTES, NativeStoryDeath39Request, WireError,
    has_native_quest_object39_shape,
};

#[test]
fn actual_3145_first_room_hostile_reports_are_exact_38_byte_envelopes() {
    // Actual C# NativeJob9EarlyStoryOracle run51739035423
    // job159945370163, fixed 38-byte request construction for the four
    // first-room actors. All four actual death/progress assertions passed,
    // plus actor402 replay. Full oracle later failed at the terminal.
    for (actor, first_two) in [
        (402, [0x92, 0x01]),
        (403, [0x93, 0x01]),
        (404, [0x94, 0x01]),
        (405, [0x95, 0x01]),
    ] {
        let mut body = [0; 38];
        body[..2].copy_from_slice(&first_two);
        assert_eq!(NATIVE_STORY_DEATH39_BYTES, body.len());
        let request = NativeStoryDeath39Request::decode(&body).unwrap();
        assert_eq!(request.actor_candidate(), actor);
        assert_eq!(request.reported_owner_field(), 0);
        assert!(request.has_observed_zero_tail());
        assert_eq!(request.opaque_tail(), &[0; 34]);
        assert_eq!(request.raw(), &body);
        assert_eq!(request.encode(), body);
        assert!(!has_native_quest_object39_shape(&body));
    }
}

#[test]
fn narrow_length_and_actor_bounds_with_unknown_tail_preserved() {
    for len in [0, 4, 37, 39, 70, 74] {
        assert_eq!(
            NativeStoryDeath39Request::decode(&vec![0; len]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut body = [0; 38];
    assert_eq!(
        NativeStoryDeath39Request::decode(&body),
        Err(WireError::InvalidBodyValue)
    );
    body[2] = 1;
    assert_eq!(
        NativeStoryDeath39Request::decode(&body),
        Err(WireError::InvalidBodyValue)
    );
    body[2] = 0;
    body[0] = 0xff;
    body[1] = 0xff;
    body[4] = 0x34;
    body[5] = 0x12;
    body[37] = 0xfe;
    let request = NativeStoryDeath39Request::decode(&body).unwrap();
    assert_eq!(request.actor_candidate(), u16::MAX);
    assert_eq!(request.reported_owner_field(), 0x1234);
    assert!(!request.has_observed_zero_tail());
    assert_eq!(request.encode(), body);
}

#[test]
fn original_quest_object_shape_is_not_ordinary_hostile_report() {
    // Actual original3425 object fixture run51731867659
    // job159922549806 used exact 74B with code109001851.
    let mut object = [0; 74];
    object[..4].copy_from_slice(&109001851u32.to_le_bytes());
    object[4] = 0xff;
    object[5] = 0xff;
    object[37] = 1;
    assert!(has_native_quest_object39_shape(&object));
    assert!(has_native_quest_object39_shape(&object[..70]));
    assert!(!has_native_quest_object39_shape(&object[..69]));
    assert_eq!(
        NativeStoryDeath39Request::decode(&object),
        Err(WireError::InvalidBodyLength)
    );
    for offset in [4, 5, 6, 35, 37] {
        let mut bad = object;
        bad[offset] ^= 1;
        assert!(!has_native_quest_object39_shape(&bad));
    }
    // The original predicate does not inspect bytes36 or 38 onward.
    // This tests syntax only and does not permit an object action.
    object[36] = 0xfe;
    object[38] = 0xa1;
    object[73] = 0x25;
    assert!(has_native_quest_object39_shape(&object));
}
