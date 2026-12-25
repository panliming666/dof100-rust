use dof100_wire::{
    NATIVE_TUTORIAL_EXIT42_REPLY_KEY, NativeTutorialExit42Request, ObservedOrdinaryTutorialExit42,
    PreparedOrdinaryTutorialExit42Body, WireError,
};

fn observed() -> ObservedOrdinaryTutorialExit42 {
    ObservedOrdinaryTutorialExit42 {
        before_role_id: 1,
        returned_role_id: 1,
        job: 9,
        dungeon: 10001,
        before_dungeon_phase: true,
        returned_town_phase: true,
        tutorial_finished_before: true,
        tutorial_finished_after: true,
        actual_return_confirmed: true,
        town: 38,
        area: 0,
        x: 1677,
        y: 222,
        direction: 5,
    }
}

#[test]
fn actual_csharp_job9_tutorial_exit_empty_request_and_ack_byte() {
    // Real isolated synthetic MySQL NativeJob9TutorialOracle run51716557836,
    // job159872911429; CRC/ISIZE-verified gzip, command42 raw request "",
    // beforeDungeon map61013, returned Town38/0/1677/222/5 subject role1,
    // tutorial true, Lv2/EXP1248/fatigue156 unchanged. Captured class1
    // ACK42 body is literally 01. No N23/N24 body was captured.
    let request = NativeTutorialExit42Request::decode(&[]).unwrap();
    assert!(request.uninterpreted_body().is_empty());
    assert!(request.encode().is_empty());
    let prepared = PreparedOrdinaryTutorialExit42Body::new(request, Some(observed())).unwrap();
    assert_eq!(prepared.body(), &[1]);
    assert_eq!(prepared.encode_body(), [1]);
    assert_eq!(NATIVE_TUTORIAL_EXIT42_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_TUTORIAL_EXIT42_REPLY_KEY.opcode, 42);
}

#[test]
fn opaque_source_compatibility_does_not_expand_captured_success_scope() {
    let body = [42, 0, 255, 1, 2];
    let request = NativeTutorialExit42Request::decode(&body).unwrap();
    assert_eq!(request.uninterpreted_body(), &body);
    assert_eq!(request.encode(), body);
    // The original main handler does not read the bytes. We preserve them,
    // but this closed actual-empty preparation cannot certify another shape.
    assert_eq!(
        PreparedOrdinaryTutorialExit42Body::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
    let oversized = vec![0; dof100_wire::MAX_FRAME_LENGTH];
    assert_eq!(
        NativeTutorialExit42Request::decode(&oversized),
        Err(WireError::FrameTooLarge)
    );
}

#[test]
fn unknown_wrong_role_route_phase_and_unconfirmed_return_refuse_preparation() {
    let request = NativeTutorialExit42Request::decode(&[]).unwrap();
    let f = observed();
    assert_eq!(
        PreparedOrdinaryTutorialExit42Body::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        ObservedOrdinaryTutorialExit42 {
            before_role_id: 0,
            returned_role_id: 0,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            before_role_id: 65536,
            returned_role_id: 65536,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            returned_role_id: 2,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            job: 10,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            dungeon: 7115,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            before_dungeon_phase: false,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            returned_town_phase: false,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            tutorial_finished_before: false,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            tutorial_finished_after: false,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            actual_return_confirmed: false,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            area: 1,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            x: 450,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            y: 234,
            ..f
        },
        ObservedOrdinaryTutorialExit42 {
            direction: 4,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinaryTutorialExit42Body::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
