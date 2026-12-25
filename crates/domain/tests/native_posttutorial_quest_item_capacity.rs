use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::*};
use std::num::NonZeroU64;

fn observation() -> CompleteRewardBagObservation<'static> {
    CompleteRewardBagObservation {
        scope: TownRewardScope {
            realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
            owner: AccountId::new(2).unwrap(),
            character: CharacterId::new(3).unwrap(),
            role_revision: 4,
            selection_generation: NonZeroU64::new(5).unwrap(),
        },
        rules: CurrentRewardRules::VerifiedCn100NoRelevantOverride,
        job: 9,
        growth: 0,
        expansion_stage: Some(0),
        complete_main_bag: true,
        complete_bag_locks: true,
        rows: &[],
        locked_slots: &[],
    }
}

fn stack(slot: u16, quantity: u64) -> ObservedRewardBagRow {
    ObservedRewardBagRow {
        slot,
        item: FIRST_STORY_QUEST_ITEM,
        quantity,
    }
}

#[test]
fn seventh_item_metadata_matches_actual_original_implementation_scope() {
    let o = observation();
    let item = job9_3145_quest_item_metadata(o.rules, 9, 0).unwrap();
    assert_eq!(item.template, 10165055);
    assert_eq!((item.category_first, item.category_last), (177, 232));
    assert_eq!(item.current_stack_capacity, i32::MAX as u32);
    assert!(!item.separate_copies);
    assert_eq!((item.worn_slot, item.rarity), (-1, -1));
    assert_eq!((item.required_level, item.max_durability), (0, 0));
    for (stage, last) in [(0, 208), (1, 216), (2, 224), (3, 232)] {
        assert_eq!(item.available_range(stage), Some((177, last)));
    }
    assert_eq!(item.available_range(4), None);
    assert_eq!(
        job9_3145_quest_item_metadata(CurrentRewardRules::Unknown, 9, 0),
        None
    );
    assert_eq!(job9_3145_quest_item_metadata(o.rules, 9, 1), None);
    assert_eq!(job9_3145_quest_item_metadata(o.rules, 10, 0), None);
}

#[test]
fn full_quest_tab_needs_same_unlocked_stack_below_cap_or_real_empty_position() {
    let o = observation();
    let mut rows: Vec<_> = (177..=208)
        .map(|slot| stack(slot, i32::MAX as u64))
        .collect();
    let full = CompleteRewardBagObservation { rows: &rows, ..o };
    let shape = assess_3145_reward_capacity(full).unwrap();
    assert_eq!(shape.scope, o.scope);
    assert_eq!(shape.quest_item_unlocked_empty, 0);
    assert!(!shape.quest_item_merge_available);
    assert!(!shape.fits_capacity_only());

    rows[2].quantity -= 1;
    let merge = CompleteRewardBagObservation { rows: &rows, ..o };
    let shape = assess_3145_reward_capacity(merge).unwrap();
    assert!(shape.quest_item_merge_available);
    assert!(shape.fits_capacity_only());
    let locked = assess_3145_reward_capacity(CompleteRewardBagObservation {
        locked_slots: &[179],
        ..merge
    })
    .unwrap();
    assert!(!locked.quest_item_merge_available);
    assert!(!locked.fits_capacity_only());

    rows[2].quantity += 1;
    rows.pop();
    let empty = CompleteRewardBagObservation { rows: &rows, ..o };
    let shape = assess_3145_reward_capacity(empty).unwrap();
    assert_eq!(shape.quest_item_unlocked_empty, 1);
    assert!(!shape.quest_item_merge_available);
    assert!(shape.fits_capacity_only());
    let locked_empty = assess_3145_reward_capacity(CompleteRewardBagObservation {
        locked_slots: &[208],
        ..empty
    })
    .unwrap();
    assert!(!locked_empty.fits_capacity_only());
}

#[test]
fn unsupported_position_never_merges_and_equipment_tab_is_independent() {
    let o = observation();
    let mut rows: Vec<_> = (177..=208)
        .map(|slot| stack(slot, i32::MAX as u64))
        .collect();
    rows.push(stack(216, 1));
    let base = CompleteRewardBagObservation { rows: &rows, ..o };
    assert!(
        !assess_3145_reward_capacity(base)
            .unwrap()
            .fits_capacity_only()
    );
    let expanded = assess_3145_reward_capacity(CompleteRewardBagObservation {
        expansion_stage: Some(1),
        ..base
    })
    .unwrap();
    assert!(expanded.quest_item_merge_available);
    assert_eq!(
        (expanded.quest_item_first, expanded.quest_item_last),
        (177, 216)
    );
    assert!(expanded.fits_capacity_only());

    let gear: Vec<_> = (9..=35)
        .map(|slot| ObservedRewardBagRow {
            slot,
            item: 101010438,
            quantity: 1,
        })
        .collect();
    let short_gear =
        assess_3145_reward_capacity(CompleteRewardBagObservation { rows: &gear, ..o }).unwrap();
    assert_eq!(short_gear.equipment.unlocked_empty, 5);
    assert_eq!(short_gear.quest_item_unlocked_empty, 32);
    assert!(!short_gear.fits_capacity_only());
}

#[test]
fn unknown_rules_or_corrupt_bag_state_never_means_empty_capacity() {
    let o = observation();
    let duplicate = [stack(177, 1), stack(177, 2)];
    let zero = [stack(177, 0)];
    let too_big = [stack(177, i32::MAX as u64 + 1)];
    let bad_slot = [stack(1, 1)];
    for invalid in [
        CompleteRewardBagObservation {
            rules: CurrentRewardRules::Unknown,
            ..o
        },
        CompleteRewardBagObservation {
            expansion_stage: None,
            ..o
        },
        CompleteRewardBagObservation {
            complete_main_bag: false,
            ..o
        },
        CompleteRewardBagObservation {
            complete_bag_locks: false,
            ..o
        },
        CompleteRewardBagObservation {
            rows: &duplicate,
            ..o
        },
        CompleteRewardBagObservation { rows: &zero, ..o },
        CompleteRewardBagObservation {
            rows: &too_big,
            ..o
        },
        CompleteRewardBagObservation {
            rows: &bad_slot,
            ..o
        },
        CompleteRewardBagObservation {
            locked_slots: &[177, 177],
            ..o
        },
    ] {
        assert_eq!(assess_3145_reward_capacity(invalid), None);
    }
}
