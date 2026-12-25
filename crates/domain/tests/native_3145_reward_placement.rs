use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_3145_reward_placement::*,
    native_posttutorial_rewards::{
        CompleteRewardBagObservation, CurrentRewardRules, FIRST_STORY_QUEST_ITEM,
        ObservedRewardBagRow, TownRewardScope,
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
fn bag<'a>(
    rows: &'a [ObservedRewardBagRow],
    locked: &'a [u16],
) -> CompleteRewardBagObservation<'a> {
    CompleteRewardBagObservation {
        scope: scope(),
        rules: CurrentRewardRules::VerifiedCn100NoRelevantOverride,
        job: 9,
        growth: 0,
        expansion_stage: Some(0),
        complete_main_bag: true,
        complete_bag_locks: true,
        rows,
        locked_slots: locked,
    }
}
fn metadata(clean: &[u16]) -> VacantRewardMetadata<'_> {
    VacantRewardMetadata {
        scope: scope(),
        complete: true,
        clean_vacant_slots: clean,
    }
}

#[test]
fn actual_csharp_observed_bag_shape_produces_exact_seven_ordered_placements() {
    // Original actual oracle run51739917156 observed one random card at slot9.
    // It is only an existing observed row, not a generated or required prize.
    let before = [row(9, 35903, 1)];
    let plan = plan_3145_reward_placement(
        bag(&before, &[]),
        metadata(&[10, 11, 12, 13, 14, 15, 177]),
        scope(),
    )
    .unwrap();
    assert_eq!(plan.scope(), scope());
    assert_eq!(plan.before(), before);
    assert_eq!(
        plan.after(),
        [
            row(9, 35903, 1),
            row(10, 101010438, 1),
            row(11, 400080187, 1),
            row(12, 400130184, 1),
            row(13, 400180184, 1),
            row(14, 400230182, 1),
            row(15, 400280189, 1),
            row(177, FIRST_STORY_QUEST_ITEM, 1),
        ]
    );
    let originals = [
        (177, FIRST_STORY_QUEST_ITEM, None),
        (10, 101010438, Some(45)),
        (11, 400080187, Some(40)),
        (12, 400130184, Some(34)),
        (13, 400180184, Some(32)),
        (14, 400230182, Some(26)),
        (15, 400280189, Some(26)),
    ];
    for (actual, (slot, item, durability)) in plan.placements().iter().zip(originals) {
        assert_eq!(
            *actual,
            RewardPlacement {
                slot,
                item,
                quantity_after: 1,
                kind: PlacementKind::NewVacant {
                    initial_durability: durability,
                },
            }
        );
    }
    assert_eq!(plan.placements().len(), 7);
}

#[test]
fn first_compatible_stack_uses_observed_order_and_gear_is_a_separate_copy() {
    let before = [
        row(182, FIRST_STORY_QUEST_ITEM, 17),
        row(177, FIRST_STORY_QUEST_ITEM, 6),
        row(9, 101010438, 1),
    ];
    let clean = [10, 11, 12, 13, 14, 15];
    let plan = plan_3145_reward_placement(bag(&before, &[]), metadata(&clean), scope()).unwrap();
    assert_eq!(
        plan.placements()[0],
        RewardPlacement {
            slot: 182,
            item: FIRST_STORY_QUEST_ITEM,
            quantity_after: 18,
            kind: PlacementKind::MergeExisting {
                expected_quantity: 17,
            },
        }
    );
    assert_eq!(plan.placements()[1].slot, 10);
    assert!(plan.after().contains(&before[1]));
    assert!(plan.after().contains(&before[2]));
    assert!(plan.after().contains(&row(10, 101010438, 1)));
    assert_eq!(plan.before(), before);

    // A lock skips the original matching stack and a locked empty gear slot.
    let locked = plan_3145_reward_placement(
        bag(&before, &[182, 10]),
        metadata(&[11, 12, 13, 14, 15, 16]),
        scope(),
    )
    .unwrap();
    assert_eq!(locked.placements()[0].slot, 177);
    assert_eq!(locked.placements()[0].quantity_after, 7);
    assert_eq!(locked.placements()[1].slot, 11);
    assert!(locked.after().contains(&before[0]));
}

#[test]
fn full_or_locked_quest_stacks_and_expansion_use_source_slot_order() {
    let before = [row(177, FIRST_STORY_QUEST_ITEM, i32::MAX as u64)];
    let plan = plan_3145_reward_placement(
        bag(&before, &[178]),
        metadata(&[9, 10, 11, 12, 13, 14, 179]),
        scope(),
    )
    .unwrap();
    assert_eq!(plan.placements()[0].slot, 179);
    assert_eq!(
        plan.placements()[0].kind,
        PlacementKind::NewVacant {
            initial_durability: None
        }
    );
    assert_eq!(plan.placements()[1].slot, 9);
    assert!(plan.after().contains(&before[0]));

    let full_gear: Vec<_> = (9..=40).map(|slot| row(slot, 101010438, 1)).collect();
    assert_eq!(
        plan_3145_reward_placement(bag(&full_gear, &[]), metadata(&[177]), scope()),
        Err(RewardPlacementError::InsufficientCapacity)
    );
    let expanded = CompleteRewardBagObservation {
        expansion_stage: Some(1),
        ..bag(&full_gear, &[41])
    };
    let plan =
        plan_3145_reward_placement(expanded, metadata(&[42, 43, 44, 45, 46, 47, 177]), scope())
            .unwrap();
    assert_eq!(plan.placements()[1].slot, 42);
    assert_eq!(plan.placements()[6].slot, 47);
}

#[test]
fn unresolved_original_vacant_metadata_refuses_whole_plan_not_next_slot() {
    let prior = [row(9, 35903, 1)];
    // Quest slot 177 and first vacant gear slot10 are the native choices.
    // Later clean positions do not permit skipping an unresolved original slot.
    for clean in [
        &[10, 11, 12, 13, 14, 15, 178][..],
        &[11, 12, 13, 14, 15, 16, 177][..],
        &[10, 11, 12, 13, 14, 16, 177][..],
    ] {
        assert_eq!(
            plan_3145_reward_placement(bag(&prior, &[]), metadata(clean), scope()),
            Err(RewardPlacementError::UnknownVacantMetadata)
        );
    }
    assert_eq!(prior, [row(9, 35903, 1)]);
    for clean in [&[9, 10, 11, 12, 13, 14, 15, 177][..], &[10, 10, 177][..]] {
        assert_eq!(
            plan_3145_reward_placement(bag(&prior, &[]), metadata(clean), scope()),
            Err(RewardPlacementError::InconsistentMetadata)
        );
    }
}

#[test]
fn no_unknown_bag_metadata_or_foreign_scope_can_make_a_placement_plan() {
    let base = bag(&[], &[]);
    let clean = [9, 10, 11, 12, 13, 14, 177];
    for state in [
        CompleteRewardBagObservation {
            complete_main_bag: false,
            ..base
        },
        CompleteRewardBagObservation {
            complete_bag_locks: false,
            ..base
        },
        CompleteRewardBagObservation {
            expansion_stage: None,
            ..base
        },
        CompleteRewardBagObservation {
            rules: CurrentRewardRules::Unknown,
            ..base
        },
    ] {
        assert_eq!(
            plan_3145_reward_placement(state, metadata(&clean), scope()),
            Err(RewardPlacementError::UnknownBagOrMetadata)
        );
    }
    assert_eq!(
        plan_3145_reward_placement(
            base,
            VacantRewardMetadata {
                complete: false,
                ..metadata(&clean)
            },
            scope()
        ),
        Err(RewardPlacementError::UnknownBagOrMetadata)
    );
    let stale = TownRewardScope {
        role_revision: 3,
        ..scope()
    };
    assert_eq!(
        plan_3145_reward_placement(
            base,
            VacantRewardMetadata {
                scope: stale,
                ..metadata(&clean)
            },
            scope()
        ),
        Err(RewardPlacementError::WrongScope)
    );
}
