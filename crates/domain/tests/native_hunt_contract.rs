use dof100_domain::native_hunts::{
    HuntCreditSource, HuntDungeon, HuntEligibility, HuntKind, HuntMonster, HuntProjection,
    NativeHuntError, VerifiedHuntCredit, definition, definitions, plan_credit, project_quest,
    project_remaining, projection_record,
};

const ELIGIBLE: HuntEligibility = HuntEligibility {
    accepted: true,
    completed: false,
    step_eligible: true,
    character_eligible: true,
};

fn event(dungeon: u32, monster: u32) -> VerifiedHuntCredit {
    VerifiedHuntCredit {
        dungeon,
        monster,
        kind: HuntKind::Enemy,
        difficulty: 2,
        boss: false,
        unconsumed: true,
    }
}

fn compare_projection(quest: u16, goals: &[u16], initial: u32) {
    let entry = definition(quest).unwrap();
    assert_eq!(
        entry
            .targets
            .iter()
            .map(|target| target.goal)
            .collect::<Vec<_>>(),
        goals
    );
    let zero = vec![0; goals.len()];
    assert_eq!(
        project_quest(quest, &zero).unwrap().packed_remaining,
        initial
    );
    let states = [
        zero,
        goals
            .iter()
            .enumerate()
            .map(|(index, &goal)| i32::from(if index == 0 { goal } else { goal / 2 }))
            .collect(),
        goals.iter().copied().map(i32::from).collect(),
        goals.iter().map(|&goal| i32::from(goal) + 1).collect(),
    ];
    for counters in states {
        let untouched = counters.clone();
        let remaining: Vec<_> = goals
            .iter()
            .zip(&counters)
            .map(|(&goal, &done)| (i32::from(goal) - done).max(0) as u32)
            .collect();
        let total = remaining.iter().sum();
        let packed = remaining[0]
            + 512 * remaining[1]
            + 262144 * remaining.get(2).copied().unwrap_or_default();
        assert_eq!(
            project_quest(quest, &counters).unwrap(),
            HuntProjection {
                total_remaining: total,
                packed_remaining: packed,
            }
        );
        let bytes = projection_record(quest, &counters).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), quest);
        assert_eq!(
            u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]),
            packed
        );
        assert_eq!(counters, untouched);
    }
}

macro_rules! native_case {
    ($name:ident, $quest:expr, $goals:expr, $initial:expr) => {
        #[test]
        fn $name() {
            compare_projection($quest, $goals, $initial);
        }
    };
}

native_case!(quest_674, 674, &[1, 1, 1], 262657);
native_case!(quest_675, 675, &[1, 1, 1], 262657);
native_case!(quest_2635, 2635, &[1, 1], 513);
native_case!(quest_2942, 2942, &[3, 1], 515);
native_case!(quest_3203, 3203, &[4, 6, 7], 1838084);
native_case!(quest_3260, 3260, &[15, 10], 5135);
native_case!(quest_3263, 3263, &[20, 15], 7700);
native_case!(quest_3472, 3472, &[25, 1], 537);
native_case!(quest_3520, 3520, &[25, 1], 537);
native_case!(quest_3542, 3542, &[10, 15, 1], 269834);
native_case!(quest_3574, 3574, &[1, 1, 1], 262657);
native_case!(quest_3577, 3577, &[3, 6, 9], 2362371);
native_case!(quest_3583, 3583, &[10, 10, 5], 1315850);
native_case!(quest_3731, 3731, &[25, 25], 12825);
native_case!(quest_3739, 3739, &[1, 1, 1], 262657);
native_case!(quest_6115, 6115, &[150, 3], 1686);
native_case!(quest_7344, 7344, &[1, 1], 513);
native_case!(quest_8723, 8723, &[5, 5], 2565);
native_case!(quest_13031, 13031, &[100, 3], 1636);
native_case!(quest_13033, 13033, &[100, 3], 1636);
native_case!(quest_13036, 13036, &[100, 3], 1636);
native_case!(quest_13037, 13037, &[100, 3], 1636);
native_case!(quest_13040, 13040, &[100, 3], 1636);
native_case!(quest_13041, 13041, &[100, 3], 1636);
native_case!(quest_13044, 13044, &[110, 3], 1646);
native_case!(quest_13047, 13047, &[120, 3], 1656);
native_case!(quest_13050, 13050, &[130, 3], 1666);
native_case!(quest_13053, 13053, &[140, 3], 1676);
native_case!(quest_13056, 13056, &[150, 3], 1686);
native_case!(quest_13605, 13605, &[1, 1], 513);
native_case!(quest_13606, 13606, &[4, 4], 2052);
native_case!(quest_17004, 17004, &[1, 1, 1], 262657);

#[test]
fn exact_catalog_membership_and_special_sources() {
    assert_eq!(
        definitions()
            .iter()
            .map(|entry| entry.quest)
            .collect::<Vec<_>>(),
        [
            674, 675, 2635, 2942, 3203, 3260, 3263, 3472, 3520, 3542, 3574, 3577, 3583, 3731, 3739,
            6115, 7344, 8723, 13031, 13033, 13036, 13037, 13040, 13041, 13044, 13047, 13050, 13053,
            13056, 13605, 13606, 17004,
        ]
    );
    assert_eq!(
        definition(2942).unwrap().source,
        HuntCreditSource::CommittedEkernRun
    );
    assert_eq!(
        definition(17004).unwrap().source,
        HuntCreditSource::SanctuaryAccountTransaction
    );
    assert_eq!(definition(3443), None);
    assert_eq!(
        project_quest(65500, &[]),
        Err(NativeHuntError::UnknownQuest)
    );
}

#[test]
fn actual_three_targets_count_separately() {
    assert_eq!(
        plan_credit(3203, &[1, 2, 3], ELIGIBLE, event(24, 272)),
        Ok(Some(vec![1, 3, 3]))
    );
    assert_eq!(
        plan_credit(3203, &[1, 2, 3], ELIGIBLE, event(24, 280)),
        Ok(Some(vec![1, 2, 4]))
    );
    assert_eq!(
        plan_credit(3203, &[1, 2, 3], ELIGIBLE, event(25, 272)),
        Ok(None)
    );
    assert_eq!(
        plan_credit(3203, &[1, 2, 3], ELIGIBLE, event(24, 999)),
        Ok(None)
    );
}

#[test]
fn difficulty_and_cross_dungeon_targets_match_native_facts() {
    let kill = event(311, 63767);
    assert_eq!(
        plan_credit(2635, &[0, 0], ELIGIBLE, kill),
        Ok(Some(vec![1, 0]))
    );
    assert_eq!(
        plan_credit(2635, &[0, 0], ELIGIBLE, event(314, 63796)),
        Ok(Some(vec![0, 1]))
    );
    assert_eq!(
        plan_credit(2635, &[0, 0], ELIGIBLE, event(314, 63767)),
        Ok(None)
    );
    assert_eq!(
        plan_credit(
            2635,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                difficulty: 1,
                ..kill
            },
        ),
        Ok(None)
    );
}

#[test]
fn passive_object_does_not_credit_enemy_signal() {
    let object = event(87, 10197);
    assert_eq!(plan_credit(3577, &[0, 0, 0], ELIGIBLE, object), Ok(None));
    assert_eq!(
        plan_credit(
            3577,
            &[0, 0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                kind: HuntKind::PassiveObject,
                ..object
            },
        ),
        Ok(Some(vec![0, 1, 0]))
    );
}

#[test]
fn district_boss_credits_both_slots_but_not_other_district_or_kind() {
    let kill = event(141, 9001);
    assert_eq!(
        plan_credit(13031, &[0, 0], ELIGIBLE, kill),
        Ok(Some(vec![1, 0]))
    );
    let boss = VerifiedHuntCredit { boss: true, ..kill };
    assert_eq!(
        plan_credit(13031, &[0, 0], ELIGIBLE, boss),
        Ok(Some(vec![1, 1]))
    );
    assert_eq!(
        plan_credit(13031, &[100, 2], ELIGIBLE, boss),
        Ok(Some(vec![100, 3]))
    );
    assert_eq!(plan_credit(13031, &[100, 3], ELIGIBLE, boss), Ok(None));
    assert_eq!(
        plan_credit(
            13031,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                dungeon: 44,
                ..boss
            }
        ),
        Ok(None)
    );
    assert_eq!(
        plan_credit(
            13031,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                kind: HuntKind::PassiveObject,
                ..boss
            },
        ),
        Ok(None)
    );
}

#[test]
fn exact_boss_only_target_needs_boss_confirmation() {
    let kill = event(100000177, 107002223);
    assert_eq!(plan_credit(8723, &[0, 0], ELIGIBLE, kill), Ok(None));
    assert_eq!(
        plan_credit(
            8723,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit { boss: true, ..kill }
        ),
        Ok(Some(vec![1, 0]))
    );
    assert_eq!(
        plan_credit(
            8723,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                dungeon: 100000176,
                boss: true,
                ..kill
            },
        ),
        Ok(None)
    );
}

#[test]
fn eligibility_and_repeat_are_fail_closed_without_mutation() {
    let kill = event(24, 271);
    let before = [0, 0, 0];
    for eligibility in [
        HuntEligibility {
            accepted: false,
            ..ELIGIBLE
        },
        HuntEligibility {
            completed: true,
            ..ELIGIBLE
        },
        HuntEligibility {
            step_eligible: false,
            ..ELIGIBLE
        },
        HuntEligibility {
            character_eligible: false,
            ..ELIGIBLE
        },
    ] {
        assert_eq!(plan_credit(3203, &before, eligibility, kill), Ok(None));
    }
    assert_eq!(
        plan_credit(
            3203,
            &before,
            ELIGIBLE,
            VerifiedHuntCredit {
                unconsumed: false,
                ..kill
            },
        ),
        Ok(None)
    );
    assert_eq!(before, [0, 0, 0]);
}

#[test]
fn over_goal_native_save_is_preserved_without_reducing_counts() {
    let before = [8, 0, 9];
    assert_eq!(
        plan_credit(3203, &before, ELIGIBLE, event(24, 272)),
        Ok(Some(vec![8, 1, 9]))
    );
    assert_eq!(
        plan_credit(3203, &before, ELIGIBLE, event(24, 271)),
        Ok(None)
    );
    assert_eq!(
        project_quest(3203, &before).unwrap(),
        HuntProjection {
            total_remaining: 6,
            packed_remaining: 3072
        }
    );
    assert_eq!(before, [8, 0, 9]);
}

#[test]
fn paid_run_and_account_transaction_are_projection_only() {
    assert_eq!(
        plan_credit(
            2942,
            &[0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                kind: HuntKind::PassiveObject,
                ..event(5097, 53764)
            },
        ),
        Err(NativeHuntError::DeferredCreditSource)
    );
    assert_eq!(
        plan_credit(
            17004,
            &[0, 0, 0],
            ELIGIBLE,
            VerifiedHuntCredit {
                boss: true,
                ..event(400002115, 109013881)
            },
        ),
        Err(NativeHuntError::DeferredCreditSource)
    );
    assert_eq!(
        project_quest(2942, &[0, 0]).unwrap().packed_remaining,
        0x203
    );
    assert_eq!(
        project_quest(17004, &[0, 0, 0]).unwrap().packed_remaining,
        0x40201
    );
}

#[test]
fn native_projection_rejects_invalid_shapes_and_preserves_maximum_bits() {
    for (goals, counts) in [
        (&[][..], &[][..]),
        (&[1][..], &[0][..]),
        (&[1, 1, 1, 1][..], &[0, 0, 0, 0][..]),
        (&[1, 1][..], &[0][..]),
    ] {
        assert_eq!(
            project_remaining(goals, counts),
            Err(NativeHuntError::InvalidShape)
        );
    }
    for goals in [[0, 1], [512, 1]] {
        assert_eq!(
            project_remaining(&goals, &[0, 0]),
            Err(NativeHuntError::InvalidGoal)
        );
    }
    assert_eq!(
        plan_credit(3203, &[-1, 0, 0], ELIGIBLE, event(24, 271)),
        Err(NativeHuntError::InvalidCounter)
    );
    assert_eq!(
        project_remaining(&[511, 511, 511], &[0, 0, 0]).unwrap(),
        HuntProjection {
            total_remaining: 1533,
            packed_remaining: 0x07ff_ffff
        }
    );
    assert_eq!(
        projection_record(674, &[0, 0, 0]),
        Ok([0xa2, 0x02, 0x01, 0x02, 0x04, 0])
    );
    assert_eq!(
        projection_record(3520, &[0, 0]),
        Ok([0xc0, 0x0d, 0x19, 0x02, 0, 0])
    );
}

#[test]
fn every_direct_target_has_independent_credit_and_wrong_kind_control() {
    for entry in definitions()
        .iter()
        .filter(|entry| entry.source == HuntCreditSource::Ordinary)
    {
        for (index, target) in entry.targets.iter().enumerate() {
            let dungeon = match target.dungeon {
                HuntDungeon::Exact(id) => id,
                HuntDungeon::Listed(ids) => ids[0],
            };
            let monster = match target.monster {
                HuntMonster::Exact(id) => id,
                HuntMonster::Any | HuntMonster::Boss => 1,
            };
            let accepted = VerifiedHuntCredit {
                dungeon,
                monster,
                kind: target.kind,
                difficulty: target.minimum_difficulty.max(0),
                boss: target.boss_only || target.monster == HuntMonster::Boss,
                unconsumed: true,
            };
            let mut remaining: Vec<_> = entry
                .targets
                .iter()
                .map(|target| i32::from(target.goal))
                .collect();
            remaining[index] -= 1;
            let complete: Vec<_> = entry
                .targets
                .iter()
                .map(|target| i32::from(target.goal))
                .collect();
            assert_eq!(
                plan_credit(entry.quest, &remaining, ELIGIBLE, accepted),
                Ok(Some(complete))
            );
            let wrong_kind = match target.kind {
                HuntKind::Enemy => HuntKind::PassiveObject,
                HuntKind::PassiveObject => HuntKind::Enemy,
            };
            assert_eq!(
                plan_credit(
                    entry.quest,
                    &remaining,
                    ELIGIBLE,
                    VerifiedHuntCredit {
                        kind: wrong_kind,
                        ..accepted
                    }
                ),
                Ok(None)
            );
        }
    }
}
