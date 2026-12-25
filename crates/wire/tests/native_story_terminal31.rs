use dof100_wire::{
    MessageKey, NATIVE_STORY_TERMINAL31_KEY, NativeStoryDeath39Request, NativeStoryResultScope46,
    NativeStoryTerminal31Shape, ObservedNativeStoryTerminal31, WireError,
};

fn observation() -> ObservedNativeStoryTerminal31 {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    ObservedNativeStoryTerminal31 {
        before: scope,
        after: scope,
        observed_terminal_actor: 429,
        same_current_loaded_ordinary_run: true,
        before_dungeon_phase: true,
        after_dungeon_phase: true,
        started_before: false,
        started_after: true,
        published_before: false,
        published_after: false,
    }
}

fn actor_body(actor: u16) -> [u8; 38] {
    let mut raw = [0; 38];
    raw[..2].copy_from_slice(&actor.to_le_bytes());
    raw
}

#[test]
fn actual_3145_terminal_actor_source_notification_shape_is_not_settlement() {
    // Actual C# oracle: map76126 actor429, N31 occurred exactly once;
    // SettlementStarted true, SettlementPublished false, ready objective.
    // Source new byte[1] proves the exact value; this is not a raw capture.
    let raw = actor_body(429);
    let request = NativeStoryDeath39Request::decode(&raw).unwrap();
    let body = [0];
    let shape = NativeStoryTerminal31Shape::decode(
        request,
        Some(observation()),
        NATIVE_STORY_TERMINAL31_KEY,
        &body,
    )
    .unwrap();
    assert_eq!(shape.raw(), &body);
}

#[test]
fn wrong_or_unknown_terminal_observation_and_duplicate_notification_reject() {
    let raw = actor_body(429);
    let request = NativeStoryDeath39Request::decode(&raw).unwrap();
    assert_eq!(
        NativeStoryTerminal31Shape::decode(request, None, NATIVE_STORY_TERMINAL31_KEY, &[0]),
        Err(WireError::InvalidBodyValue)
    );
    let good = observation();
    let mut wrong_owner = good;
    wrong_owner.after.owner_id = 2;
    let mut wrong_role = good;
    wrong_role.after.role_id = 2;
    let mut wrong_map = good;
    wrong_map.before.map = 76125;
    wrong_map.after.map = 76125;
    for bad in [
        wrong_owner,
        wrong_role,
        wrong_map,
        ObservedNativeStoryTerminal31 {
            observed_terminal_actor: 428,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            started_before: true,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            started_after: false,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            published_before: true,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            published_after: true,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            same_current_loaded_ordinary_run: false,
            ..good
        },
        ObservedNativeStoryTerminal31 {
            after_dungeon_phase: false,
            ..good
        },
    ] {
        assert_eq!(
            NativeStoryTerminal31Shape::decode(
                request,
                Some(bad),
                NATIVE_STORY_TERMINAL31_KEY,
                &[0],
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    let earlier_actor = actor_body(428);
    assert_eq!(
        NativeStoryTerminal31Shape::decode(
            NativeStoryDeath39Request::decode(&earlier_actor).unwrap(),
            Some(good),
            NATIVE_STORY_TERMINAL31_KEY,
            &[0],
        ),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn class_one_quest_accept_is_not_the_terminal_notification() {
    let raw = actor_body(429);
    let request = NativeStoryDeath39Request::decode(&raw).unwrap();
    assert_eq!(
        NativeStoryTerminal31Shape::decode(
            request,
            Some(observation()),
            MessageKey {
                class: 1,
                opcode: 31,
            },
            &[0],
        ),
        Err(WireError::UnsupportedMessage)
    );
    for body in [&[][..], &[0, 0][..]] {
        assert_eq!(
            NativeStoryTerminal31Shape::decode(
                request,
                Some(observation()),
                NATIVE_STORY_TERMINAL31_KEY,
                body,
            ),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(
        NativeStoryTerminal31Shape::decode(
            request,
            Some(observation()),
            NATIVE_STORY_TERMINAL31_KEY,
            &[1],
        ),
        Err(WireError::InvalidBodyValue)
    );
}
