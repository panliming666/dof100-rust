use dof100_wire::{
    NATIVE_STORY_PLAY_RESULT34_KEY, NativeStoryResult46Request, NativeStoryResultScope46,
    ObservedNativeStoryResult46, PreparedNativeStoryPlayResult34, WireError,
};

fn observed() -> ObservedNativeStoryResult46 {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    ObservedNativeStoryResult46 {
        before: scope,
        after: scope,
        observed_solo_result_member: 1,
        observed_rank: 0,
        observed_elapsed_ms: 557,
        same_active_ordinary_story_run: true,
        before_dungeon_phase: true,
        after_dungeon_phase: true,
        terminal_clear_started: true,
        published_before: false,
        published_after: true,
        actual_new_saved_result_confirmed: true,
    }
}

#[test]
fn actual_3145_zero_request_and_source_derived_solo_play_result() {
    // Actual C# NativeJob9EarlyStoryOracle run51739917156 job159948199035
    // SUCCESS; fixture sends 16 zero bytes. Actual DIAG reports role1,
    // dungeon3, rank0, elapsed557, N34 len16; actual result and duplicate
    // persistent behavior PASS. Exact bytes are derived from original
    // PlayResult constructor, not a full raw capture. Owner token is synthetic.
    let body = [0; 16];
    let request = NativeStoryResult46Request::decode(&body).unwrap();
    assert_eq!(request.reported_rank(), Some(0));
    assert_eq!(request.raw(), &body);
    assert_eq!(request.encode(), body);
    let prepared = PreparedNativeStoryPlayResult34::new(request, Some(observed())).unwrap();
    let golden = [
        0, 0x2d, 0x02, 0, 0, 0, 0, 1, 1, 1, 0, 0x2d, 0x02, 0, 0, 0,
    ];
    assert_eq!(prepared.body(), &golden);
    assert_eq!(prepared.encode_body(), golden);
    assert_eq!(NATIVE_STORY_PLAY_RESULT34_KEY.class, 0);
    assert_eq!(NATIVE_STORY_PLAY_RESULT34_KEY.opcode, 34);
}

#[test]
fn original_rank_presence_fallback_and_other_bytes_preserved_without_result() {
    let empty = NativeStoryResult46Request::decode(&[]).unwrap();
    assert_eq!(empty.reported_rank(), None);
    assert_eq!(empty.ordinary_rank_with_source_fallback(), 0);
    assert_eq!(
        PreparedNativeStoryPlayResult34::new(empty, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
    let mut body = [0; 42];
    body[10] = 17;
    body[41] = 0xab;
    let request = NativeStoryResult46Request::decode(&body).unwrap();
    assert_eq!(request.reported_rank(), Some(17));
    assert_eq!(request.ordinary_rank_with_source_fallback(), 17);
    assert_eq!(request.encode(), body);
    assert_eq!(
        PreparedNativeStoryPlayResult34::new(request, Some(observed())),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn mismatched_or_replayed_or_unknown_actual_result_never_prepares() {
    let request = NativeStoryResult46Request::decode(&[0; 16]).unwrap();
    let f = observed();
    assert_eq!(
        PreparedNativeStoryPlayResult34::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for after in [
        NativeStoryResultScope46 {
            owner_id: 2,
            ..f.after
        },
        NativeStoryResultScope46 {
            role_id: 2,
            ..f.after
        },
        NativeStoryResultScope46 {
            active_quest: 4873,
            ..f.after
        },
        NativeStoryResultScope46 {
            dungeon: 61,
            ..f.after
        },
        NativeStoryResultScope46 {
            map: 76125,
            ..f.after
        },
    ] {
        assert_eq!(
            PreparedNativeStoryPlayResult34::new(
                request,
                Some(ObservedNativeStoryResult46 { after, ..f }),
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    for bad in [
        ObservedNativeStoryResult46 {
            observed_solo_result_member: 2,
            ..f
        },
        ObservedNativeStoryResult46 {
            observed_rank: 1,
            ..f
        },
        ObservedNativeStoryResult46 {
            observed_elapsed_ms: u32::MAX,
            ..f
        },
        ObservedNativeStoryResult46 {
            same_active_ordinary_story_run: false,
            ..f
        },
        ObservedNativeStoryResult46 {
            before_dungeon_phase: false,
            ..f
        },
        ObservedNativeStoryResult46 {
            after_dungeon_phase: false,
            ..f
        },
        ObservedNativeStoryResult46 {
            terminal_clear_started: false,
            ..f
        },
        ObservedNativeStoryResult46 {
            published_before: true,
            ..f
        },
        ObservedNativeStoryResult46 {
            published_after: false,
            ..f
        },
        ObservedNativeStoryResult46 {
            actual_new_saved_result_confirmed: false,
            ..f
        },
    ] {
        assert_eq!(
            PreparedNativeStoryPlayResult34::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
