use dof100_wire::{
    NATIVE_STORY_LOAD37_REPLY_KEY, NATIVE_STORY_READY30_KEY, NativeStoryLoad37Request,
    NativeStoryLoadRoom37, NativeStoryLoadScope37, ObservedNativeStoryLoad37,
    PreparedNativeStoryLoad37Parts, WireError,
};

fn observed() -> ObservedNativeStoryLoad37 {
    let scope = NativeStoryLoadScope37 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3425,
        dungeon: 61,
        map: 76331,
    };
    let room = NativeStoryLoadRoom37 {
        map: 76331,
        x: 1,
        y: 0,
    };
    ObservedNativeStoryLoad37 {
        before: scope,
        after: scope,
        pending_room_before: Some(room),
        loaded_room_after: Some(room),
        pending_room_cleared: true,
        before_dungeon_select_phase: true,
        after_dungeon_phase: true,
        same_active_ordinary_story_run: true,
        actual_load_confirmed: true,
    }
}

#[test]
fn original_story_loading_empty_request_and_source_ordered_pair() {
    // Actual C# isolated MySQL NativeQuestObjectWalletMySqlRegression
    // run51731867659 job159922549806 loaded maps76330/76331 with empty C37.
    // The actual success assertions and logged 1B ACK/5B N30 lengths plus
    // the original builders establish these bodies, not a raw hex trace.
    // Owner and full pending/loaded observation below are synthetic facts.
    let request = NativeStoryLoad37Request::decode(&[]).unwrap();
    assert_eq!(request.uninterpreted_body(), &[]);
    assert!(request.encode().is_empty());
    let prepared = PreparedNativeStoryLoad37Parts::new(request, Some(observed())).unwrap();
    assert_eq!(prepared.reply_body(), &[1]);
    assert_eq!(prepared.ready_body(), &[0; 5]);
    assert_eq!(NATIVE_STORY_LOAD37_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_STORY_LOAD37_REPLY_KEY.opcode, 37);
    assert_eq!(NATIVE_STORY_READY30_KEY.class, 0);
    assert_eq!(NATIVE_STORY_READY30_KEY.opcode, 30);
    assert_eq!(
        prepared.ordered_parts(),
        [
            (NATIVE_STORY_LOAD37_REPLY_KEY, &[1][..]),
            (NATIVE_STORY_READY30_KEY, &[0; 5][..]),
        ]
    );
}

#[test]
fn opaque_body_preserved_but_not_a_prepared_success() {
    let body = [0xff, 0, 0x42, 0x81];
    let request = NativeStoryLoad37Request::decode(&body).unwrap();
    assert_eq!(request.uninterpreted_body(), &body);
    assert_eq!(request.encode(), body);
    assert_eq!(
        PreparedNativeStoryLoad37Parts::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn no_matching_current_scope_room_or_confirmed_load_no_preparation() {
    let request = NativeStoryLoad37Request::decode(&[]).unwrap();
    let f = observed();
    assert_eq!(
        PreparedNativeStoryLoad37Parts::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for after in [
        NativeStoryLoadScope37 {
            owner_id: 2,
            ..f.after
        },
        NativeStoryLoadScope37 {
            role_id: 2,
            ..f.after
        },
        NativeStoryLoadScope37 {
            active_quest: 3426,
            ..f.after
        },
        NativeStoryLoadScope37 {
            dungeon: 62,
            ..f.after
        },
        NativeStoryLoadScope37 {
            map: 76330,
            ..f.after
        },
    ] {
        assert_eq!(
            PreparedNativeStoryLoad37Parts::new(
                request,
                Some(ObservedNativeStoryLoad37 { after, ..f })
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    for bad in [
        ObservedNativeStoryLoad37 {
            pending_room_before: None,
            ..f
        },
        ObservedNativeStoryLoad37 {
            loaded_room_after: None,
            ..f
        },
        ObservedNativeStoryLoad37 {
            loaded_room_after: Some(NativeStoryLoadRoom37 {
                map: 76331,
                x: 2,
                y: 0,
            }),
            ..f
        },
        ObservedNativeStoryLoad37 {
            pending_room_cleared: false,
            ..f
        },
        ObservedNativeStoryLoad37 {
            before_dungeon_select_phase: false,
            ..f
        },
        ObservedNativeStoryLoad37 {
            after_dungeon_phase: false,
            ..f
        },
        ObservedNativeStoryLoad37 {
            same_active_ordinary_story_run: false,
            ..f
        },
        ObservedNativeStoryLoad37 {
            actual_load_confirmed: false,
            ..f
        },
    ] {
        assert_eq!(
            PreparedNativeStoryLoad37Parts::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
