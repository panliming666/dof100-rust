use dof100_wire::{
    NATIVE_STORY_ENTRY16_REPLY_KEY, NativeStoryEntry16Request, ObservedNativeStoryEntry16,
    PreparedNativeStoryEntry16Body, WireError,
};

fn observed() -> ObservedNativeStoryEntry16 {
    ObservedNativeStoryEntry16 {
        before_owner_id: 1,
        after_owner_id: 1,
        before_role_id: 1,
        after_role_id: 1,
        active_quest: 3145,
        accepted_story_route_dungeon: 3,
        after_dungeon: 3,
        after_difficulty: 0,
        original_route_first_map: 76121,
        after_map: 76121,
        before_fatigue: 156,
        after_fatigue: 155,
        before_town_phase: true,
        after_dungeon_select_phase: true,
        actual_ordinary_story_entry_confirmed: true,
        actual_paid_saved_state_confirmed: true,
    }
}

#[test]
fn actual_3145_request_and_source_derived_paid_reply() {
    // Actual C# NativeJob9EarlyStoryOracle, run51739035423
    // job159945370163, exact source fixture [03 00 00 00, 21 zeros].
    // Actual paid entry assertion, wrong gate rejection and logged
    // ack-select-dungeon16 body=4 passed before later terminal failure.
    // The ACK builder plus known synthetic role1 gives these four bytes;
    // this is not a full raw response capture or successful entire oracle.
    let mut body = [0; 25];
    body[0] = 3;
    let request = NativeStoryEntry16Request::decode(&body).unwrap();
    assert_eq!(request.requested_dungeon(), 3);
    assert_eq!(request.requested_difficulty(), 0);
    assert_eq!(request.opaque_tail(), &[0; 20]);
    assert_eq!(request.encode(), body);
    let prepared = PreparedNativeStoryEntry16Body::new(request, Some(observed())).unwrap();
    assert_eq!(prepared.body(), &[1, 3, 1, 0]);
    assert_eq!(prepared.encode_body(), [1, 3, 1, 0]);
    assert_eq!(NATIVE_STORY_ENTRY16_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_STORY_ENTRY16_REPLY_KEY.opcode, 16);
}

#[test]
fn prefix_and_opaque_tail_preserved_without_generic_entry_success() {
    for len in 0..5 {
        assert_eq!(
            NativeStoryEntry16Request::decode(&vec![0; len]),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(
        NativeStoryEntry16Request::decode(&[3, 0, 0, 0, 5]),
        Err(WireError::InvalidBodyValue)
    );
    let body = [0x78, 0x56, 0x34, 0x12, 4, 0xab, 0xcd];
    let request = NativeStoryEntry16Request::decode(&body).unwrap();
    assert_eq!(request.requested_dungeon(), 0x12345678);
    assert_eq!(request.requested_difficulty(), 4);
    assert_eq!(request.opaque_tail(), &[0xab, 0xcd]);
    assert_eq!(request.raw(), &body);
    assert_eq!(request.encode(), body);
    assert_eq!(
        PreparedNativeStoryEntry16Body::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
    let mut unknown_tail = [0; 25];
    unknown_tail[0] = 3;
    unknown_tail[24] = 1;
    let request = NativeStoryEntry16Request::decode(&unknown_tail).unwrap();
    assert_eq!(
        PreparedNativeStoryEntry16Body::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn unknown_scope_gate_payment_or_phase_never_prepares_success() {
    let mut body = [0; 25];
    body[0] = 3;
    let request = NativeStoryEntry16Request::decode(&body).unwrap();
    let f = observed();
    assert_eq!(
        PreparedNativeStoryEntry16Body::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        ObservedNativeStoryEntry16 {
            after_owner_id: 2,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_role_id: 2,
            ..f
        },
        ObservedNativeStoryEntry16 {
            active_quest: 0,
            ..f
        },
        ObservedNativeStoryEntry16 {
            accepted_story_route_dungeon: 61,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_dungeon: 61,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_difficulty: 1,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_map: 76122,
            ..f
        },
        ObservedNativeStoryEntry16 {
            before_fatigue: 0,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_fatigue: 156,
            ..f
        },
        ObservedNativeStoryEntry16 {
            before_town_phase: false,
            ..f
        },
        ObservedNativeStoryEntry16 {
            after_dungeon_select_phase: false,
            ..f
        },
        ObservedNativeStoryEntry16 {
            actual_ordinary_story_entry_confirmed: false,
            ..f
        },
        ObservedNativeStoryEntry16 {
            actual_paid_saved_state_confirmed: false,
            ..f
        },
    ] {
        assert_eq!(
            PreparedNativeStoryEntry16Body::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    // Synthetic different same-role ID proves correct LE projection,
    // not a real second account or captured ACK.
    let other = ObservedNativeStoryEntry16 {
        before_role_id: 0x1234,
        after_role_id: 0x1234,
        ..f
    };
    assert_eq!(
        PreparedNativeStoryEntry16Body::new(request, Some(other))
            .unwrap()
            .encode_body(),
        [1, 3, 0x34, 0x12]
    );
}
