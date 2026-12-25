use dof100_wire::{
    MessageKey, NATIVE_FREE_CARD71_REPLY_KEY, NATIVE_STORY_EXIT42_REPLY_KEY,
    NativeFreeCard71ReplyShape, NativeStoryExit42ReplyShape, NativeStoryResultScope46,
    NativeTutorialExit42Request, ObservedSoloStoryFreeCardExit, ObservedSoloStoryReturn42,
    WireError,
};

fn card_observation() -> ObservedSoloStoryFreeCardExit {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    ObservedSoloStoryFreeCardExit {
        before: scope,
        after_card: scope,
        same_current_ordinary_solo_run: true,
        card_index: 1,
        member_slot: 0,
        settlement_published: true,
        free_claimed_before: false,
        free_claimed_after: true,
        observed_no_paid_card_owner: true,
    }
}

// Source-derived exact owner shape for actual logged free card index1, member0.
// The original fixture logged length33 and these indices, not raw owner bytes.
const OWNERS: [u8; 33] = [
    1, 255, 255, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0,
    0, 255, 255, 0, 0, 255, 255, 0, 0,
];

fn observed_card() -> NativeFreeCard71ReplyShape<'static> {
    NativeFreeCard71ReplyShape::decode(
        Some(card_observation()),
        NATIVE_FREE_CARD71_REPLY_KEY,
        &OWNERS,
    )
    .unwrap()
}

fn return_observation() -> ObservedSoloStoryReturn42 {
    ObservedSoloStoryReturn42 {
        returned_owner_id: 1,
        returned_role_id: 1,
        same_run_exit_confirmed: true,
        returned_town_phase: true,
        pre_entry_position: (38, 2, 1677, 222, 5),
        returned_position: (38, 2, 1677, 222, 5),
    }
}

#[test]
fn actual_3145_free_card_owner_source_shape_and_ordinary_c42_return() {
    let card = observed_card();
    assert_eq!(card.raw(), &OWNERS);
    assert_eq!(card.card_index(), 1);
    assert_eq!(NATIVE_FREE_CARD71_REPLY_KEY.class, 1);
    let request = NativeTutorialExit42Request::decode(&[]).unwrap();
    let reply = NativeStoryExit42ReplyShape::decode(
        request,
        card,
        Some(return_observation()),
        NATIVE_STORY_EXIT42_REPLY_KEY,
        &[1],
    )
    .unwrap();
    assert_eq!(reply.raw(), &[1]);
}

#[test]
fn unknown_paid_duplicate_or_other_owner_shape_rejects() {
    let good = card_observation();
    for observed in [
        None,
        Some(ObservedSoloStoryFreeCardExit {
            observed_no_paid_card_owner: false,
            ..good
        }),
        Some(ObservedSoloStoryFreeCardExit {
            free_claimed_before: true,
            ..good
        }),
        Some(ObservedSoloStoryFreeCardExit {
            member_slot: 1,
            ..good
        }),
        Some(ObservedSoloStoryFreeCardExit {
            card_index: 4,
            ..good
        }),
    ] {
        assert_eq!(
            NativeFreeCard71ReplyShape::decode(observed, NATIVE_FREE_CARD71_REPLY_KEY, &OWNERS),
            Err(WireError::InvalidBodyValue)
        );
    }
    let wrong_key = MessageKey {
        class: 0,
        opcode: 71,
    };
    assert_eq!(
        NativeFreeCard71ReplyShape::decode(Some(good), wrong_key, &OWNERS),
        Err(WireError::UnsupportedMessage)
    );
    for index in 0..OWNERS.len() {
        let mut bad = OWNERS;
        bad[index] ^= 1;
        assert_eq!(
            NativeFreeCard71ReplyShape::decode(Some(good), NATIVE_FREE_CARD71_REPLY_KEY, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
}

#[test]
fn ordinary_return_rejects_unknown_scope_different_position_and_failure_ack() {
    let request = NativeTutorialExit42Request::decode(&[]).unwrap();
    let card = observed_card();
    let good = return_observation();
    for observed in [
        None,
        Some(ObservedSoloStoryReturn42 {
            returned_owner_id: 2,
            ..good
        }),
        Some(ObservedSoloStoryReturn42 {
            returned_role_id: 2,
            ..good
        }),
        Some(ObservedSoloStoryReturn42 {
            returned_town_phase: false,
            ..good
        }),
        Some(ObservedSoloStoryReturn42 {
            returned_position: (38, 0, 1677, 222, 5),
            ..good
        }),
    ] {
        assert_eq!(
            NativeStoryExit42ReplyShape::decode(
                request,
                card,
                observed,
                NATIVE_STORY_EXIT42_REPLY_KEY,
                &[1],
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        NativeStoryExit42ReplyShape::decode(
            request,
            card,
            Some(good),
            NATIVE_STORY_EXIT42_REPLY_KEY,
            &[0, 20, 0],
        ),
        Err(WireError::InvalidBodyLength)
    );
}
