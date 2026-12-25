use dof100_wire::{
    NATIVE_STORY_ROOM45_REPLY_KEY, NativeStoryRoom45Request, NativeStoryRoom45Transition,
    ObservedNativeStoryCellMove45, PreparedNativeStoryCellMove45Body, WireError,
};

fn observed() -> ObservedNativeStoryCellMove45 {
    ObservedNativeStoryCellMove45 {
        before_role_id: 1,
        after_role_id: 1,
        active_quest: 3425,
        before_dungeon: 61,
        after_dungeon: 61,
        before_map: 76330,
        after_map: 76331,
        target_x: 1,
        target_y: 0,
        active_ordinary_story_route: true,
        before_dungeon_phase: true,
        after_dungeon_select_phase: true,
        actual_move_confirmed: true,
    }
}

#[test]
fn actual_csharp_story_object_room64_request_and_one_byte_ack() {
    // Actual C# isolated MySQL NativeQuestObjectWalletMySqlRegression,
    // run51731867659 job159922549806. Source fixture supplies exact 64B
    // request [1,0,62 zero bytes]. Actual assertion checks ACK first byte
    // success and map76331; log records siroco-chain-move45 body=1.
    // Together with original builder this establishes exact one byte 01,
    // not a raw hex capture or a claim about low-level quest3145.
    let mut body = [0; 64];
    body[0] = 1;
    let request = NativeStoryRoom45Request::decode(&body).unwrap();
    assert_eq!((request.x(), request.y()), (1, 0));
    assert_eq!(request.transition(), NativeStoryRoom45Transition::Cell);
    assert_eq!(request.raw(), &body);
    assert_eq!(request.encode(), body);
    let prepared = PreparedNativeStoryCellMove45Body::new(request, Some(observed())).unwrap();
    assert_eq!(prepared.body(), &[1]);
    assert_eq!(prepared.encode_body(), [1]);
    assert_eq!(NATIVE_STORY_ROOM45_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_STORY_ROOM45_REPLY_KEY.opcode, 45);
}

#[test]
fn strict_story_route_lengths_transition_and_all_opaque_bytes() {
    for len in [0, 1, 2, 10, 63, 65, 99, 101] {
        assert_eq!(
            NativeStoryRoom45Request::decode(&vec![0; len]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut invalid = [0; 64];
    invalid[10] = 2;
    assert_eq!(
        NativeStoryRoom45Request::decode(&invalid),
        Err(WireError::InvalidBodyValue)
    );
    // Source permits these forms syntactically. They are synthetic parser
    // fixtures, not observed actual moves nor evidence of a layer target.
    let mut layer = [0; 100];
    layer[0] = 7;
    layer[1] = 9;
    layer[10] = 1;
    layer[11] = 0xfe;
    layer[99] = 0x55;
    let request = NativeStoryRoom45Request::decode(&layer).unwrap();
    assert_eq!((request.x(), request.y()), (7, 9));
    assert_eq!(request.transition(), NativeStoryRoom45Transition::Layer);
    assert_eq!(request.raw(), &layer);
    assert_eq!(request.encode(), layer);
    assert_eq!(
        PreparedNativeStoryCellMove45Body::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
    let mut extended_cell = [0; 100];
    extended_cell[0] = 1;
    let request = NativeStoryRoom45Request::decode(&extended_cell).unwrap();
    assert_eq!(request.transition(), NativeStoryRoom45Transition::Cell);
    assert_eq!(
        PreparedNativeStoryCellMove45Body::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn shape_cannot_establish_current_route_room_or_success() {
    let mut body = [0; 64];
    body[0] = 1;
    // Keep arbitrary remaining bytes without claiming to interpret them.
    body[20] = 55;
    body[63] = 255;
    let request = NativeStoryRoom45Request::decode(&body).unwrap();
    assert_eq!(request.raw(), &body);
    let f = observed();
    assert_eq!(
        PreparedNativeStoryCellMove45Body::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        ObservedNativeStoryCellMove45 {
            before_role_id: 0,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            after_role_id: 2,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            active_quest: 0,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            after_dungeon: 62,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            before_map: 0,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            after_map: 0,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            after_map: f.before_map,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            target_x: 2,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            active_ordinary_story_route: false,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            before_dungeon_phase: false,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            after_dungeon_select_phase: false,
            ..f
        },
        ObservedNativeStoryCellMove45 {
            actual_move_confirmed: false,
            ..f
        },
    ] {
        assert_eq!(
            PreparedNativeStoryCellMove45Body::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
