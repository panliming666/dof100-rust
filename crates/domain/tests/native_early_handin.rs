use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_3145_reward_placement::{RewardPlacementError, VacantRewardMetadata},
    native_early_handin::*,
    native_initial_career::{InitialSkill, initial_career},
    native_level_progression::{NaturalPoints, OriginalLevelXp},
    native_posttutorial_rewards::{
        CompleteRewardBagObservation, CurrentRewardRules, ObservedRewardBagRow, TownRewardScope,
    },
};
use std::num::NonZeroU64;

fn scope() -> TownRewardScope {
    TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        character: CharacterId::new(3).unwrap(),
        role_revision: 4,
        selection_generation: NonZeroU64::new(5).unwrap(),
    }
}
fn row(slot: u16, item: u32, quantity: u64) -> ObservedRewardBagRow {
    ObservedRewardBagRow {
        slot,
        item,
        quantity,
    }
}
fn return_evidence() -> StoryReturnEvidence {
    let entered = NonZeroU64::new(7).unwrap();
    StoryReturnEvidence {
        scope: scope(),
        entered,
        persisted_clear_entry: entered,
        persisted_card_entry: entered,
        original_terminal_clear_observed: true,
        original_settlement_published_observed: true,
        original_return_observed: true,
    }
}
fn observed<'a>(
    quest: u32,
    skills: &'a [InitialSkill],
    rows: &'a [ObservedRewardBagRow],
    clean: &'a [u16],
) -> EarlyHandInObservation<'a> {
    let (progression, accepted, completed, ready) = if quest == 3145 {
        (
            OriginalLevelXp::restore(5, 7972).unwrap(),
            &[3145][..],
            &[][..],
            SavedHandInReady::Story3145 {
                evidence: return_evidence(),
                raw_wisdom_ready: true,
            },
        )
    } else {
        (
            OriginalLevelXp::restore(6, 9640).unwrap(),
            &[4873][..],
            &[3145][..],
            SavedHandInReady::Town4873 {
                scope: scope(),
                raw_dialogue_ready: true,
            },
        )
    };
    EarlyHandInObservation {
        scope: scope(),
        complete_quest_ledger: true,
        current_player: true,
        original_character_eligible: true,
        original_hand_in_validated: true,
        ordinary_campaign: true,
        tutorial_finished: true,
        town_phase: true,
        no_active_run: true,
        stage: Some(ContentStage::Level100),
        job: 9,
        growth: 0,
        accepted,
        effective_accepted: accepted,
        completed,
        effective_completed: completed,
        progression,
        gold: 1132,
        fatigue: 155,
        remaining: Some(0),
        ready,
        // Exact inactive-modifier test scope. The actual C# ordinary oracle
        // reward amount was observed, not a log of every effect expiration.
        effects: EarlyHandInEffects {
            scope: scope(),
            quest_drug_active: Some(false),
            growth_contract_active: Some(false),
            battle_pass_activity_open: Some(false),
        },
        skills: EarlyHandInSkillFacts {
            scope: scope(),
            complete: true,
            skills,
            sp_spent: 0,
            tp_spent: 0,
            sp_bonus: 0,
            tp_bonus: 0,
            profession_absent: true,
            available_points: progression.natural_points(),
        },
        bag: CompleteRewardBagObservation {
            scope: scope(),
            rules: CurrentRewardRules::VerifiedCn100NoRelevantOverride,
            job: 9,
            growth: 0,
            expansion_stage: Some(0),
            complete_main_bag: true,
            complete_bag_locks: true,
            rows,
            locked_slots: &[],
        },
        vacant_metadata: Some(VacantRewardMetadata {
            scope: scope(),
            complete: true,
            clean_vacant_slots: clean,
        }),
    }
}
const CLEAN: &[u16] = &[10, 11, 12, 13, 14, 15, 177];

#[test]
fn actual_3145_observation_composes_xp_ledger_and_seven_placements_only() {
    let career = initial_career(9, 0).unwrap();
    let before = [row(9, 35903, 1)];
    let o = observed(3145, career.skills(), &before, CLEAN);
    let plan = plan_early_handin(o, scope(), 3145).unwrap();
    assert_eq!(plan.scope(), scope());
    assert_eq!(plan.quest(), 3145);
    assert_eq!(plan.progression().before, o.progression);
    assert_eq!(
        plan.progression().after,
        OriginalLevelXp::restore(6, 9640).unwrap()
    );
    assert_eq!(plan.progression().applied_character_exp, 1668);
    assert_eq!(
        plan.progression().natural_points_increase,
        NaturalPoints { sp: 30, tp: 0 }
    );
    assert_eq!((plan.gold_before(), plan.gold_after()), (1132, 1132));
    assert_eq!(plan.fatigue_unchanged(), 155);
    assert_eq!(plan.accepted_before(), [3145]);
    assert!(plan.completed_before().is_empty());
    assert!(plan.accepted_after().is_empty());
    assert_eq!(plan.completed_after(), [3145]);
    assert_eq!(plan.clear_ready_for(), 3145);
    let EarlyHandInBag::Placement(bag) = plan.bag() else {
        panic!("expected fixed seven items");
    };
    assert_eq!(bag.before(), before);
    assert_eq!(
        bag.after(),
        [
            row(9, 35903, 1),
            row(10, 101010438, 1),
            row(11, 400080187, 1),
            row(12, 400130184, 1),
            row(13, 400180184, 1),
            row(14, 400230182, 1),
            row(15, 400280189, 1),
            row(177, 10165055, 1),
        ]
    );
    assert_eq!(bag.placements().len(), 7);
    let mut skills = career.skills().to_vec();
    skills.sort_unstable_by_key(|skill| skill.id);
    assert_eq!(plan.skills_unchanged(), skills);
    // Re-observe the unchanged before-state: a pure result is not a commit.
    assert_eq!(plan_early_handin(o, scope(), 3145).unwrap(), plan);
    assert_eq!(before, [row(9, 35903, 1)]);
}

#[test]
fn independently_observed_4873_dialogue_composes_xp_wallet_but_no_items() {
    let career = initial_career(9, 0).unwrap();
    let rows = [
        row(9, 35903, 1),
        row(10, 101010438, 1),
        row(11, 400080187, 1),
        row(12, 400130184, 1),
        row(13, 400180184, 1),
        row(14, 400230182, 1),
        row(15, 400280189, 1),
        row(177, 10165055, 1),
    ];
    let o = EarlyHandInObservation {
        vacant_metadata: None,
        ..observed(4873, career.skills(), &rows, &[])
    };
    let plan = plan_early_handin(o, scope(), 4873).unwrap();
    assert_eq!(
        plan.progression().after,
        OriginalLevelXp::restore(6, 10258).unwrap()
    );
    assert_eq!(plan.progression().applied_character_exp, 618);
    assert_eq!(
        plan.progression().natural_points_increase,
        NaturalPoints { sp: 0, tp: 0 }
    );
    assert_eq!((plan.gold_before(), plan.gold_after()), (1132, 1233));
    assert_eq!(plan.accepted_before(), [4873]);
    assert_eq!(plan.completed_before(), [3145]);
    assert!(plan.accepted_after().is_empty());
    assert_eq!(plan.completed_after(), [3145, 4873]);
    assert_eq!(plan.clear_ready_for(), 4873);
    assert_eq!(plan.bag(), &EarlyHandInBag::Preserve(rows.to_vec()));
    assert_eq!(plan.fatigue_unchanged(), 155);
    // No capacity condition for an item-free quest.
    let full: Vec<_> = (9..=40).map(|slot| row(slot, 101010438, 1)).collect();
    let full = EarlyHandInObservation {
        bag: CompleteRewardBagObservation {
            rows: &full,
            ..o.bag
        },
        ..o
    };
    assert!(plan_early_handin(full, scope(), 4873).is_ok());
}

#[test]
fn stale_or_unsettled_story_and_nonready_town_fail_without_candidate() {
    let career = initial_career(9, 0).unwrap();
    let before = [row(9, 35903, 1)];
    let o = observed(3145, career.skills(), &before, CLEAN);
    let e = return_evidence();
    for evidence in [
        StoryReturnEvidence {
            original_terminal_clear_observed: false,
            ..e
        },
        StoryReturnEvidence {
            original_settlement_published_observed: false,
            ..e
        },
        StoryReturnEvidence {
            original_return_observed: false,
            ..e
        },
        StoryReturnEvidence {
            persisted_clear_entry: NonZeroU64::new(8).unwrap(),
            ..e
        },
        StoryReturnEvidence {
            persisted_card_entry: NonZeroU64::new(8).unwrap(),
            ..e
        },
    ] {
        assert_eq!(
            plan_early_handin(
                EarlyHandInObservation {
                    ready: SavedHandInReady::Story3145 {
                        evidence,
                        raw_wisdom_ready: true,
                    },
                    ..o
                },
                scope(),
                3145
            ),
            Err(EarlyHandInError::MissingStoryReturn)
        );
    }
    let stale = TownRewardScope {
        role_revision: 3,
        ..scope()
    };
    assert_eq!(
        plan_early_handin(o, stale, 3145),
        Err(EarlyHandInError::WrongScope)
    );
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                remaining: None,
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::NotReady)
    );
    let town = observed(4873, career.skills(), &before, &[]);
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                ready: SavedHandInReady::Town4873 {
                    scope: scope(),
                    raw_dialogue_ready: false,
                },
                ..town
            },
            scope(),
            4873
        ),
        Err(EarlyHandInError::NotReady)
    );
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                accepted: &[],
                effective_accepted: &[],
                completed: &[3145, 4873],
                effective_completed: &[3145, 4873],
                ..town
            },
            scope(),
            4873
        ),
        Err(EarlyHandInError::WrongLedger)
    );
}

#[test]
fn active_unknown_effects_skills_stage_or_mixed_ledger_are_not_supported() {
    let career = initial_career(9, 0).unwrap();
    let before = [row(9, 35903, 1)];
    let o = observed(3145, career.skills(), &before, CLEAN);
    for effects in [
        EarlyHandInEffects {
            battle_pass_activity_open: Some(true),
            ..o.effects
        },
        EarlyHandInEffects {
            battle_pass_activity_open: None,
            ..o.effects
        },
        EarlyHandInEffects {
            quest_drug_active: Some(true),
            ..o.effects
        },
        EarlyHandInEffects {
            growth_contract_active: None,
            ..o.effects
        },
    ] {
        assert_eq!(
            plan_early_handin(EarlyHandInObservation { effects, ..o }, scope(), 3145),
            Err(EarlyHandInError::UnsupportedEffects)
        );
    }
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                skills: EarlyHandInSkillFacts {
                    sp_spent: 1,
                    ..o.skills
                },
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::UnsupportedSkills)
    );
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                stage: Some(ContentStage::Level95),
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::UnknownOrUnsupported)
    );
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                effective_accepted: &[],
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::WrongLedger)
    );
}

#[test]
fn whole_candidate_fails_for_unknown_or_full_bag_and_wallet_overflow() {
    let career = initial_career(9, 0).unwrap();
    let before = [row(9, 35903, 1)];
    let o = observed(3145, career.skills(), &before, CLEAN);
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                vacant_metadata: None,
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::Bag(
            RewardPlacementError::UnknownBagOrMetadata
        ))
    );
    let full: Vec<_> = (9..=40).map(|slot| row(slot, 101010438, 1)).collect();
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                bag: CompleteRewardBagObservation {
                    rows: &full,
                    ..o.bag
                },
                ..o
            },
            scope(),
            3145
        ),
        Err(EarlyHandInError::Bag(
            RewardPlacementError::InsufficientCapacity
        ))
    );
    let town = observed(4873, career.skills(), &before, &[]);
    assert_eq!(
        plan_early_handin(
            EarlyHandInObservation {
                gold: i32::MAX,
                ..town
            },
            scope(),
            4873
        ),
        Err(EarlyHandInError::Wallet)
    );
    assert_eq!(before, [row(9, 35903, 1)]);
}
