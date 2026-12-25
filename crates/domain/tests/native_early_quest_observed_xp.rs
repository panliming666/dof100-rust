//! Original C# MySQL hand-in trace comparison. Modifier flags are hypotheses,
//! not observed authorization or a role reward receipt.
use dof100_domain::{
    native_early_quest_catch_up::{NativeEarlyCatchUpFacts, observe_no_native_early_catch_up},
    native_early_quest_xp::{NativeEarlyQuestXpFacts, observe_native_early_quest_xp},
    native_level_progression::OriginalLevelXp,
};

#[test]
fn observed_c34_hand_ins_match_the_exp_candidate_and_no_catch_up() {
    // Original actual run51739917156 job159948199035 OBS C34 snapshots.
    // The actual C46 prelude was Lv5/6604 -> Lv5/7972, +1368.
    type HandIn = (u16, u8, u64, u8, u64, u32, &'static [u16]);
    let rows: [HandIn; 2] = [
        (3145, 5, 7972, 6, 9640, 1668, &[3145]),
        (4873, 6, 9640, 6, 10258, 618, &[3145, 4873]),
    ];
    for (quest, before_level, before_xp, after_level, after_xp, expected, completed) in rows {
        let before = OriginalLevelXp::restore(before_level, before_xp).unwrap();
        let after = OriginalLevelXp::restore(after_level, after_xp).unwrap();
        // Explicit source scenario: both modifiers inactive. The oracle
        // snapshots do not independently establish their live expiry state.
        let observed = observe_native_early_quest_xp(
            quest,
            NativeEarlyQuestXpFacts {
                job: Some(9),
                raw_grow: Some(0),
                progression: Some(before),
                quest_drug_active: Some(false),
                growth_contract_active: Some(false),
            },
        )
        .unwrap();
        assert_eq!(observed.pre_modifier_exp, expected);
        assert_eq!(observed.after_known_modifiers_exp, expected);
        assert_eq!(after_xp - before_xp, u64::from(expected));
        let planned = before.plan_verified_amount(u64::from(expected));
        assert_eq!(planned.after, after);
        assert_eq!(planned.applied_character_exp, u64::from(expected));

        // Real after-hand-in quest arrays are complete in this closed fixture.
        let no_increase = observe_no_native_early_catch_up(
            quest,
            NativeEarlyCatchUpFacts {
                job: Some(9),
                raw_grow: Some(0),
                ordinary_campaign: Some(true),
                progression_after_base: Some(planned.after),
                accepted: Some(&[]),
                completed: Some(completed),
            },
        )
        .unwrap();
        assert_eq!(no_increase.progression_after_base(), after);
    }
}
