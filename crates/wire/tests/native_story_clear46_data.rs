use dof100_wire::{
    NATIVE_EXPERIENCE37_KEY, NativeExperience37Shape, NativeStoryResult46Request,
    NativeStoryResultScope46, ObservedNativeExperience37, ObservedNativeStoryResult46,
    ObservedOrdinaryStoryCardRound46, ObservedOrdinaryStoryClear46Data,
    PreparedOrdinaryStoryClear46Data, WireError,
};
use std::num::NonZeroU64;

fn observed() -> ObservedOrdinaryStoryClear46Data {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    let run = NonZeroU64::MIN; // synthetic scope label, not a logged UTC tick
    ObservedOrdinaryStoryClear46Data {
        result: ObservedNativeStoryResult46 {
            before: scope,
            after: scope,
            observed_solo_result_member: 1,
            observed_rank: 0,
            observed_elapsed_ms: 611,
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
            free_item: 27800,
            paid_item: 400150177,
            free_gold: 1038,
            paid_cost: 4000,
        },
        fatigue_limit: 156,
        before_remaining_fatigue: 155,
        after_remaining_fatigue: 155,
    }
}

#[test]
fn actual_full_c46_n34_n35_n36_goldens_match_all_source_bytes() {
    // Direct raw messages from C# run51772274579/job160052237480 (158 PASS),
    // scope label descriptive synthetic; all dynamic body fields actual sample.
    let request = NativeStoryResult46Request::decode(&[0; 16]).unwrap();
    let prepared = PreparedOrdinaryStoryClear46Data::new(request, Some(observed())).unwrap();
    assert_eq!(
        prepared.play34(),
        &[0, 0x63, 0x02, 0, 0, 0, 0, 1, 1, 1, 0, 0x63, 0x02, 0, 0, 0]
    );
    let raw = prepared
        .reward35()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<String>();
    assert_eq!(
        raw,
        "58050000010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000010000000000000000000000000000000000000002000000000E040000986C000001000000000000020000000000000000A1CED91701000000000000A00F0000000000000000000000000000000000000000000000000000010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
    );
    assert_eq!(prepared.fatigue36(), &[1, 0, 0x9c, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn frozen_fields_are_not_hardcoded_to_the_observed_sample() {
    // Alternate synthetic combination to exercise body fields, NOT another
    // gameplay claim or newly rolled item. Both items occurred in original
    // ordinary card examples, but this combination is not an actual capture.
    let mut alternate = observed();
    alternate.result.observed_elapsed_ms = 557;
    alternate.round.free_item = 17201;
    alternate.round.paid_item = 27800;
    alternate.round.free_gold = 893;
    let request = NativeStoryResult46Request::decode(&[0; 16]).unwrap();
    let actual = PreparedOrdinaryStoryClear46Data::new(request, Some(alternate)).unwrap();
    assert_eq!(&actual.play34()[1..5], &557u32.to_le_bytes());
    assert_eq!(&actual.reward35()[164..168], &893u32.to_le_bytes());
    assert_eq!(&actual.reward35()[168..172], &17201u32.to_le_bytes());
    assert_eq!(&actual.reward35()[188..192], &27800u32.to_le_bytes());
}

#[test]
fn unknown_round_or_wrong_scope_fatigue_and_paid_condition_reject() {
    let request = NativeStoryResult46Request::decode(&[0; 16]).unwrap();
    let good = observed();
    let mut wrong_scope = good;
    wrong_scope.round.scope.owner_id = 2;
    let mut wrong_run = good;
    wrong_run.round.run = NonZeroU64::new(2).unwrap();
    let mut unknown_paid = good;
    unknown_paid.round.paid_item = 0;
    let mut no_paid = good;
    no_paid.round.ordinary_free_and_paid_allowed = false;
    let mut unknown_round = good;
    unknown_round.round.frozen_current_round_confirmed = false;
    let mut unknown_eligibility = good;
    unknown_eligibility
        .round
        .ordinary_item_eligibility_confirmed = false;
    let mut wrong_gold = good;
    wrong_gold.round.free_gold = 1151;
    let mut wrong_cost = good;
    wrong_cost.round.paid_cost = 0;
    let mut second_clear = good;
    second_clear.result.published_before = true;
    for bad in [
        None,
        Some(wrong_scope),
        Some(wrong_run),
        Some(unknown_paid),
        Some(no_paid),
        Some(unknown_round),
        Some(unknown_eligibility),
        Some(wrong_gold),
        Some(wrong_cost),
        Some(second_clear),
        Some(ObservedOrdinaryStoryClear46Data {
            receipt_run: NonZeroU64::new(2).unwrap(),
            ..good
        }),
        Some(ObservedOrdinaryStoryClear46Data {
            after_remaining_fatigue: 154,
            ..good
        }),
        Some(ObservedOrdinaryStoryClear46Data {
            fatigue_limit: 150,
            ..good
        }),
    ] {
        assert_eq!(
            PreparedOrdinaryStoryClear46Data::new(request, bad),
            Err(WireError::InvalidBodyValue)
        );
    }
}

#[test]
fn actual_c46_n37_sp120_and_xp_use_existing_read_only_decoder() {
    let hex = "05241F00000000000000000000780078000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
    let body: Vec<u8> = hex
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let existing = NativeExperience37Shape::decode(
        Some(ObservedNativeExperience37 {
            level: 5,
            stored_experience: 7972,
            available_sp: 120,
        }),
        NATIVE_EXPERIENCE37_KEY,
        &body,
    )
    .unwrap();
    assert_eq!(existing.raw(), body);
}
