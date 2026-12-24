use dof100_domain::native_quest_steps::{
    ChildEligibility, MapStepEntry, MapStepSnapshot, StepOrder, VerifiedMapStepClear,
    child_eligibility, group, groups, map_steps, missing_child_entries, next_step, parent_of,
    parent_ready, plan_map_step,
};
use dof100_domain::{AccountId, CharacterId};
use std::{collections::BTreeSet, num::NonZeroU64};

fn ordered_contract(parent: u16, expected: &[u16]) {
    let group = group(parent).unwrap();
    assert_eq!(group.order, StepOrder::Sequential);
    assert_eq!(group.children, expected);
    assert_eq!(parent_ready(parent, &[], &[]), Some(false));
    let mut completed = Vec::new();
    for (index, &child) in expected.iter().enumerate() {
        assert_eq!(parent_of(child), Some(parent));
        assert_eq!(next_step(parent, &completed), Some(child));
        assert_eq!(
            child_eligibility(child, &[], &completed),
            ChildEligibility::ParentInactive
        );
        assert_eq!(
            child_eligibility(child, &[parent], &completed),
            ChildEligibility::Eligible
        );
        assert_eq!(missing_child_entries(&[parent], &completed), vec![child]);
        assert!(missing_child_entries(&[parent, child], &completed).is_empty());
        for &future in &expected[index + 1..] {
            assert_eq!(
                child_eligibility(future, &[parent, future], &completed),
                ChildEligibility::OutOfOrder
            );
        }
        completed.push(child);
        assert_eq!(
            child_eligibility(child, &[parent, child], &completed),
            ChildEligibility::ChildCompleted
        );
        assert_eq!(
            parent_ready(parent, &completed, &completed),
            Some(index + 1 == expected.len())
        );
    }
    assert_eq!(next_step(parent, &completed), None);
    assert!(missing_child_entries(&[parent], &completed).is_empty());
    assert_eq!(
        child_eligibility(expected[0], &[parent], &[parent]),
        ChildEligibility::ParentCompleted
    );
    assert!(missing_child_entries(&[parent], &[parent]).is_empty());
}

macro_rules! ordered_case {
    ($test:ident, $parent:expr, $children:expr) => {
        #[test]
        fn $test() {
            ordered_contract($parent, $children);
        }
    };
}

ordered_case!(quest_3146, 3146, &[3157, 3054]);
ordered_case!(quest_3249, 3249, &[3609, 3610]);
ordered_case!(quest_3273, 3273, &[5149, 5150]);
ordered_case!(quest_3286, 3286, &[3613, 3614]);
ordered_case!(quest_3347, 3347, &[3425, 3426]);
ordered_case!(quest_3458, 3458, &[3472, 3473]);
ordered_case!(quest_3466, 3466, &[3474, 3475]);
ordered_case!(quest_3469, 3469, &[3476, 3477]);
ordered_case!(quest_3492, 3492, &[3510, 3511]);
ordered_case!(quest_3494, 3494, &[3817, 3818]);
ordered_case!(quest_3521, 3521, &[3555, 3556, 3557]);
ordered_case!(quest_3525, 3525, &[3558, 3559, 3560]);
ordered_case!(quest_3532, 3532, &[3561, 3562, 3563]);
ordered_case!(quest_3540, 3540, &[3564, 3565]);
ordered_case!(quest_3547, 3547, &[3566, 3567]);
ordered_case!(quest_3578, 3578, &[3607, 3608]);
ordered_case!(quest_3617, 3617, &[3680, 3681]);
ordered_case!(quest_3627, 3627, &[3682, 3683]);
ordered_case!(quest_3637, 3637, &[3684, 3685]);
ordered_case!(quest_3640, 3640, &[3686, 3687, 3688]);
ordered_case!(quest_3644, 3644, &[3689, 3690, 3691]);
ordered_case!(quest_3656, 3656, &[3692, 3693]);
ordered_case!(quest_3670, 3670, &[3694, 3695]);
ordered_case!(quest_3698, 3698, &[3758, 3759]);
ordered_case!(quest_3699, 3699, &[3760, 3761]);
ordered_case!(quest_3729, 3729, &[3762, 3763]);
ordered_case!(quest_3736, 3736, &[3764, 3765]);
ordered_case!(quest_3748, 3748, &[3766, 3767]);
ordered_case!(quest_3830, 3830, &[3831, 3832]);
ordered_case!(quest_3851, 3851, &[3852, 3853]);
ordered_case!(quest_3971, 3971, &[3972, 3973]);

#[test]
fn all_known_groups_children_and_map_steps_are_unique() {
    assert_eq!(groups().len(), 32);
    assert_eq!(
        groups()
            .iter()
            .filter(|g| g.order == StepOrder::Sequential)
            .count(),
        31
    );
    assert_eq!(
        groups()
            .iter()
            .filter(|g| g.order == StepOrder::Sequential)
            .map(|g| g.children.len())
            .sum::<usize>(),
        67
    );
    let mut seen = BTreeSet::new();
    for group in groups() {
        for &id in group.children {
            assert!(seen.insert(id));
        }
    }
    assert_eq!(seen.len(), 74);
    assert_eq!(map_steps().len(), 17);
    for step in map_steps() {
        assert_eq!(parent_of(step.child), Some(step.parent));
    }
}

#[test]
fn original_parallel_8736_restores_all_unfinished_trials() {
    let parent = 8736;
    let expected = [8737, 8738, 8739, 8740, 8741, 8742, 8743];
    assert_eq!(group(parent).unwrap().order, StepOrder::Parallel);
    assert_eq!(group(parent).unwrap().children, expected);
    assert_eq!(next_step(parent, &[]), None);
    assert_eq!(missing_child_entries(&[parent], &[]), expected);
    for child in expected {
        assert_eq!(parent_of(child), Some(parent));
        assert_eq!(
            child_eligibility(child, &[parent], &[]),
            ChildEligibility::Eligible
        );
    }
    assert_eq!(
        missing_child_entries(&[parent, 8739, 8741], &[8737, 8743]),
        vec![8738, 8740, 8742]
    );
    assert_eq!(parent_ready(parent, &[], &expected), Some(true));
    assert_eq!(parent_ready(parent, &[], &expected[..6]), Some(false));
    assert!(missing_child_entries(&[parent], &[parent]).is_empty());
}

#[test]
fn restore_preserves_existing_records_only_proposes_additions_in_native_order() {
    let active = vec![3347, 8736, 3729, 3347, 3426, 111];
    let completed = vec![3425, 3762, 8739, 8741];
    let before = active.clone();
    assert_eq!(
        missing_child_entries(&active, &completed),
        vec![8737, 8738, 8740, 8742, 8743, 3763]
    );
    assert_eq!(active, before);
    assert_eq!(completed, vec![3425, 3762, 8739, 8741]);
    assert_eq!(
        missing_child_entries(&[3729, 3347], &[3762, 3425]),
        vec![3763, 3426]
    );
}

#[test]
fn child_and_parent_are_not_complete_or_eligible_by_numeric_id() {
    assert_eq!(next_step(3146, &[]), Some(3157));
    assert_eq!(
        child_eligibility(3054, &[3146, 3054], &[]),
        ChildEligibility::OutOfOrder
    );
    assert_eq!(
        child_eligibility(3054, &[3054], &[3157]),
        ChildEligibility::ParentInactive
    );
    assert_eq!(parent_of(2674), None);
    assert_eq!(group(355), None);
    assert_eq!(next_step(355, &[]), None);
    assert_eq!(parent_ready(355, &[], &[2674]), Some(false));
    assert_eq!(parent_ready(355, &[2674], &[]), Some(true));
    assert_eq!(parent_ready(3146, &[3157, 3054], &[]), Some(false));
    assert_eq!(parent_ready(3146, &[], &[3157, 3054]), Some(true));
    assert_eq!(parent_ready(65500, &[], &[]), None);
    assert_eq!(
        child_eligibility(65500, &[], &[]),
        ChildEligibility::Unmanaged
    );
}

fn entry() -> MapStepEntry {
    MapStepEntry {
        account: AccountId::new(3).unwrap(),
        character: CharacterId::new(4).unwrap(),
        stamp: NonZeroU64::new(5).unwrap(),
    }
}

fn state(chain: u16, dungeon: u32, maze: u8, map: u32) -> MapStepSnapshot {
    MapStepSnapshot {
        entry: entry(),
        chain,
        dungeon,
        maze,
        map,
        current_player: true,
        loaded: true,
        admitted_route_matches: true,
    }
}

fn proof(state: MapStepSnapshot) -> VerifiedMapStepClear {
    VerifiedMapStepClear {
        entry: state.entry,
        chain: state.chain,
        dungeon: state.dungeon,
        maze: state.maze,
        map: state.map,
        original_clear_validated: true,
    }
}

fn map_contract(parent: u16, child: u16, chain: u16, dungeon: u32, maze: u8, map: u32) {
    assert!(map_steps().iter().any(|entry| {
        (
            entry.parent,
            entry.child,
            entry.chain,
            entry.dungeon,
            entry.maze,
            entry.map,
        ) == (parent, child, chain, dungeon, maze, map)
    }));
    let g = group(parent).unwrap();
    let position = g.children.iter().position(|id| *id == child).unwrap();
    let previous = &g.children[..position];
    let s = state(chain, dungeon, maze, map);
    let evidence = proof(s);
    assert_eq!(
        plan_map_step(s, evidence, &[parent, child], previous),
        Some(child)
    );
    assert_eq!(plan_map_step(s, evidence, &[parent], previous), Some(child));
    assert_eq!(plan_map_step(s, evidence, &[child], previous), None);
    assert_eq!(
        plan_map_step(s, evidence, &[parent], &g.children[..position + 1]),
        None
    );
    if position > 0 {
        assert_eq!(
            plan_map_step(s, evidence, &[parent], &previous[..position - 1]),
            None
        );
    }
    assert_eq!(
        plan_map_step(
            MapStepSnapshot { map: 999_999, ..s },
            VerifiedMapStepClear {
                map: 999_999,
                ..evidence
            },
            &[parent],
            previous,
        ),
        None
    );
    let other_chain = if chain == parent { child } else { parent };
    let unrelated = state(other_chain, dungeon, maze, map);
    assert_eq!(
        plan_map_step(unrelated, proof(unrelated), &[parent], previous),
        None
    );
    let wrong_dungeon = state(chain, dungeon + 1, maze, map);
    assert_eq!(
        plan_map_step(wrong_dungeon, proof(wrong_dungeon), &[parent], previous),
        None
    );
    let wrong_maze = state(chain, dungeon, maze + 1, map);
    assert_eq!(
        plan_map_step(wrong_maze, proof(wrong_maze), &[parent], previous),
        None
    );
}

macro_rules! map_case {
    ($test:ident, $parent:expr, $child:expr, $chain:expr, $dungeon:expr, $maze:expr, $map:expr) => {
        #[test]
        fn $test() {
            map_contract($parent, $child, $chain, $dungeon, $maze, $map);
        }
    };
}

map_case!(map_3054, 3146, 3054, 3146, 3, 2, 76136);
map_case!(map_5150, 3273, 5150, 5150, 239, 0, 70154);
map_case!(map_3475, 3466, 3475, 3475, 7158, 0, 70320);
map_case!(map_3476, 3469, 3476, 3476, 160, 3, 70347);
map_case!(map_3511, 3492, 3511, 3511, 163, 1, 91577);
map_case!(map_3818, 3494, 3818, 3494, 163, 3, 91599);
map_case!(map_3557, 3521, 3557, 3557, 81, 1, 92217);
map_case!(map_3560, 3525, 3560, 3560, 82, 2, 92247);
map_case!(map_3565, 3540, 3565, 3565, 83, 2, 92360);
map_case!(map_3567, 3547, 3567, 3567, 84, 4, 92415);
map_case!(map_3607, 3578, 3607, 3578, 87, 3, 57858);
map_case!(map_3608, 3578, 3608, 3578, 87, 3, 57866);
map_case!(map_3683, 3627, 3683, 3627, 516, 2, 91736);
map_case!(map_3686, 3640, 3686, 3686, 517, 2, 91845);
map_case!(map_3692, 3656, 3692, 3692, 240, 5, 91986);
map_case!(map_3852, 3851, 3852, 3851, 193, 1, 70486);
map_case!(map_3973, 3971, 3973, 3973, 310, 5, 76781);

#[test]
fn same_entry_current_route_and_original_clear_proof_are_required() {
    let s = state(3494, 163, 3, 91599);
    let valid = proof(s);
    assert_eq!(plan_map_step(s, valid, &[3494], &[3817]), Some(3818));
    for invalid in [
        VerifiedMapStepClear {
            entry: MapStepEntry {
                stamp: NonZeroU64::new(6).unwrap(),
                ..s.entry
            },
            ..valid
        },
        VerifiedMapStepClear {
            entry: MapStepEntry {
                account: AccountId::new(8).unwrap(),
                ..s.entry
            },
            ..valid
        },
        VerifiedMapStepClear {
            entry: MapStepEntry {
                character: CharacterId::new(9).unwrap(),
                ..s.entry
            },
            ..valid
        },
        VerifiedMapStepClear {
            map: 91597,
            ..valid
        },
        VerifiedMapStepClear {
            chain: 3818,
            ..valid
        },
        VerifiedMapStepClear {
            dungeon: 164,
            ..valid
        },
        VerifiedMapStepClear { maze: 4, ..valid },
        VerifiedMapStepClear {
            original_clear_validated: false,
            ..valid
        },
    ] {
        assert_eq!(plan_map_step(s, invalid, &[3494], &[3817]), None);
    }
    for invalid in [
        MapStepSnapshot {
            current_player: false,
            ..s
        },
        MapStepSnapshot { loaded: false, ..s },
        MapStepSnapshot {
            admitted_route_matches: false,
            ..s
        },
    ] {
        assert_eq!(plan_map_step(invalid, valid, &[3494], &[3817]), None);
    }
    let unrelated = state(3492, 163, 1, 91599);
    assert_eq!(
        plan_map_step(unrelated, proof(unrelated), &[3494], &[3817]),
        None
    );
}

#[test]
fn escort_map_requires_the_real_additional_clear_condition() {
    let s = state(3851, 193, 1, 70486);
    let valid = proof(s);
    assert_eq!(
        plan_map_step(
            s,
            VerifiedMapStepClear {
                original_clear_validated: false,
                ..valid
            },
            &[3851],
            &[],
        ),
        None
    );
    assert_eq!(plan_map_step(s, valid, &[3851], &[]), Some(3852));
    assert_eq!(plan_map_step(s, valid, &[3851], &[3852]), None);
}
