use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, AdventureProgress1337Scope,
    GOLD_WALLET14_KEY, GoldWallet14, InventoryNotification, InventoryRow153, MessageKey,
    NATIVE_ADVENTURE_PROGRESS1337_KEY, NATIVE_EXPERIENCE37_KEY, NATIVE_FREE_CARD71_REPLY_KEY,
    NATIVE_STORY_CLEAR_FATIGUE36_KEY, NATIVE_STORY_CLEAR_REWARD35_KEY,
    NATIVE_STORY_PLAY_RESULT34_KEY, NativeFreeCard71RunScope, NativeStoryResult46Request,
    NativeStoryResultScope46, ObservedAdventureProgress1337, ObservedCommittedFreeCard71Data,
    ObservedNativeExperience37, ObservedNativeStoryResult46, ObservedOrdinaryStoryCardRound46,
    ObservedOrdinaryStoryClear46Data, ObservedSoloStoryFreeCardExit, PreparedAdventureProgress1337,
    PreparedNativeExperience37, PreparedNativeFreeCard71, PreparedOrdinaryStoryClear46Data,
};
use std::num::NonZeroU64;

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

// Independent fixture: exact measured dynamic fields from original C#
// run51776314820/job160065171839 (158 PASS). The descriptive run and
// revision labels are synthetic, not actual receipt IDs or storage proof.
fn clear_observed() -> ObservedOrdinaryStoryClear46Data {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    let run = NonZeroU64::new(8).unwrap();
    ObservedOrdinaryStoryClear46Data {
        result: ObservedNativeStoryResult46 {
            before: scope,
            after: scope,
            observed_solo_result_member: 1,
            observed_rank: 0,
            observed_elapsed_ms: 873,
            same_active_ordinary_story_run: true,
            before_dungeon_phase: true,
            after_dungeon_phase: true,
            terminal_clear_started: true,
            published_before: false,
            published_after: true,
            actual_new_saved_result_confirmed: true,
        },
        run,
        receipt_run: run,
        receipt_clear_experience: 1368,
        round: ObservedOrdinaryStoryCardRound46 {
            scope,
            run,
            pre_clear_level: 5,
            frozen_current_round_confirmed: true,
            ordinary_free_and_paid_allowed: true,
            ordinary_item_eligibility_confirmed: true,
            free_item: 400290164,
            paid_item: 100160715,
            free_gold: 975,
            paid_cost: 4000,
        },
        fatigue_limit: 156,
        before_remaining_fatigue: 155,
        after_remaining_fatigue: 155,
    }
}

#[test]
fn actual_c46_six_independent_data_projections_match_in_source_order() {
    let observed = clear_observed();
    let clear = PreparedOrdinaryStoryClear46Data::new(
        NativeStoryResult46Request::decode(&[0; 16]).unwrap(),
        Some(observed),
    )
    .unwrap();
    let experience = PreparedNativeExperience37::new(Some(ObservedNativeExperience37 {
        level: 5,
        stored_experience: 7972,
        available_sp: 120,
    }))
    .unwrap();
    let active = ActiveQuest561::new(vec![ActiveQuest561Row {
        quest: 3145,
        progress: 0,
    }])
    .unwrap();
    let a = AdventureProgress1337Scope {
        realm_id: 1,
        owner_id: 1,
        role_id: 1,
        account_revision: 7,
        role_revision: 9,
        selection_generation: 11,
    };
    let adventure = PreparedAdventureProgress1337::new(
        a,
        Some(ObservedAdventureProgress1337 {
            scope: a,
            level: 1,
            experience: 2391,
            next: 500_000_000,
            capsule: 0,
        }),
    )
    .unwrap();
    // Test comparison array only; never a runnable C46 response aggregate.
    let prepared = [
        (NATIVE_STORY_PLAY_RESULT34_KEY, clear.play34().to_vec()),
        (NATIVE_EXPERIENCE37_KEY, experience.body().to_vec()),
        (NATIVE_STORY_CLEAR_REWARD35_KEY, clear.reward35().to_vec()),
        (ACTIVE_QUEST561_KEY, active.encode()),
        (NATIVE_STORY_CLEAR_FATIGUE36_KEY, clear.fatigue36().to_vec()),
        (NATIVE_ADVENTURE_PROGRESS1337_KEY, adventure.body().to_vec()),
    ];
    let actual = [
        (
            MessageKey {
                class: 0,
                opcode: 34,
            },
            hex("00690300000000010101006903000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 37,
            },
            hex(
                "05241f00000000000000000000780078000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 35,
            },
            hex(
                "5805000001000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000001000000000000000000000000000000000000000200000000cf03000074f1db1701000000000000020000000000000000cb54f80501000000000000a00f0000000000000000000000000000000000000000000000000000010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 561,
            },
            hex("01000000490c00000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 36,
            },
            hex("01009c00000000000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 1337,
            },
            hex(
                "010028000000010000000000000057090000000000000065cd1d000000000000000000000000000000000000000000000000",
            ),
        ),
    ];
    assert_eq!(prepared, actual);
}

#[test]
fn actual_c42_first_three_data_projections_match_same_frozen_free_card() {
    // Original C42 uses the same frozen free card from C46, not the paid
    // card or a second draw. Durability is independently actual observed.
    let source = clear_observed();
    let mut attributes = [0; 143];
    attributes[1] = 40;
    let item = InventoryNotification::BagDelta(InventoryRow153 {
        slot: 9,
        template: source.round.free_item,
        quantity: 1,
        attributes,
    });
    // Actual post-credit total 975; do not derive a general wallet from
    // the frozen amount (original this particular role had zero before).
    let observed_gold = 975;
    assert_eq!(source.round.free_gold, observed_gold);
    let gold = GoldWallet14::new(observed_gold).unwrap();
    let scope = NativeFreeCard71RunScope {
        role: source.result.before,
        // Synthetic label for this test's source comparison only.
        entry_utc_ticks: 123_456_789,
    };
    let card = PreparedNativeFreeCard71::new(
        scope,
        Some(ObservedCommittedFreeCard71Data {
            run: scope,
            exit: ObservedSoloStoryFreeCardExit {
                before: scope.role,
                after_card: scope.role,
                same_current_ordinary_solo_run: true,
                card_index: 2,
                member_slot: 0,
                settlement_published: true,
                free_claimed_before: false,
                free_claimed_after: true,
                observed_no_paid_card_owner: true,
            },
            confirmed_bag_commit: true,
            first_viewer_publication: true,
        }),
    )
    .unwrap();
    // Only the first three ordinary data frames, not full C42 return.
    let prepared = [
        (item.key(), item.encode().unwrap()),
        (GOLD_WALLET14_KEY, gold.encode().to_vec()),
        (NATIVE_FREE_CARD71_REPLY_KEY, card.body().to_vec()),
    ];
    let actual = [
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            hex(
                "000100090074f1db17010000000028000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            hex(
                "000100000000000000cf0300000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 1,
                opcode: 71,
            },
            hex("01ffff0000ffff000000ff0000ffff0000ffff0000ffff0000ffff0000ffff0000"),
        ),
    ];
    assert_eq!(prepared, actual);
}
