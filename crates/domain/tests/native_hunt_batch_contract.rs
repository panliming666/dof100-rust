use dof100_domain::{
    AccountId, CharacterId,
    native_hunt_batch::{
        HuntBatchError, HuntSnapshotRow, HuntSnapshotVersion, TrustedHuntSnapshot, plan_hunt_batch,
    },
    native_hunts::{HuntEligibility, HuntKind, NativeHuntError, VerifiedHuntCredit, project_quest},
};

const ELIGIBLE: HuntEligibility = HuntEligibility {
    accepted: true,
    completed: false,
    step_eligible: true,
    character_eligible: true,
};

fn version(revision: u64) -> HuntSnapshotVersion {
    HuntSnapshotVersion {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision,
    }
}

fn row(quest: u16, counts: &[i32]) -> HuntSnapshotRow {
    HuntSnapshotRow {
        quest,
        counts: counts.to_vec(),
        eligibility: ELIGIBLE,
    }
}

fn snapshot(rows: Vec<HuntSnapshotRow>) -> TrustedHuntSnapshot {
    let ids: Vec<_> = rows.iter().map(|entry| entry.quest).collect();
    TrustedHuntSnapshot::new(version(7), true, &ids, &ids, rows).unwrap()
}

fn event(dungeon: u32, monster: u32, difficulty: i32) -> VerifiedHuntCredit {
    VerifiedHuntCredit {
        dungeon,
        monster,
        kind: HuntKind::Enemy,
        difficulty,
        boss: false,
        unconsumed: true,
    }
}

// This is an externally supplied synthetic snapshot of the next known C#
// fixture values, not a write, version advance or actor-consumption operation.
fn check_sequence(
    quest: u16,
    before: &[i32],
    credit: VerifiedHuntCredit,
    after: &[i32],
    total: u32,
    packed: u32,
) {
    let input = snapshot(vec![row(quest, before)]);
    let original = input.clone();
    let proposal = plan_hunt_batch(&input, version(7), credit)
        .unwrap()
        .unwrap();
    assert_eq!(proposal.base_version(), version(7));
    assert_eq!(proposal.changed_quests(), &[quest]);
    assert_eq!(proposal.candidate_rows(), &[row(quest, after)]);
    let progress = project_quest(quest, &proposal.candidate_rows()[0].counts).unwrap();
    assert_eq!(
        (progress.total_remaining, progress.packed_remaining),
        (total, packed)
    );
    assert_eq!(input, original);
}

#[test]
fn native_3520_production_oracle_sequence() {
    check_sequence(3520, &[0, 0], event(80, 61803, 0), &[1, 0], 25, 536);
    check_sequence(3520, &[1, 0], event(80, 66315, 0), &[1, 1], 24, 24);
    check_sequence(3520, &[24, 1], event(80, 61803, 0), &[25, 1], 0, 0);
}

#[test]
fn native_674_production_oracle_sequence() {
    check_sequence(
        674,
        &[0, 0, 0],
        event(163, 59018, 2),
        &[0, 1, 0],
        2,
        0x40001,
    );
    check_sequence(
        674,
        &[0, 1, 0],
        event(163, 63021, 3),
        &[1, 1, 0],
        1,
        0x40000,
    );
    check_sequence(674, &[1, 1, 0], event(163, 59046, 2), &[1, 1, 1], 0, 0);
}

#[test]
fn one_verified_event_plans_every_known_matching_quest_together() {
    // 13041's actual region catalog includes dungeon80 and a generic enemy
    // target. One ordinary event can legitimately advance it and quest3520.
    let input = snapshot(vec![row(13041, &[10, 0]), row(3520, &[0, 0])]);
    let original = input.clone();
    let plan = plan_hunt_batch(&input, version(7), event(80, 61803, 0))
        .unwrap()
        .unwrap();
    assert_eq!(plan.changed_quests(), &[3520, 13041]);
    assert_eq!(
        plan.candidate_rows(),
        &[row(3520, &[1, 0]), row(13041, &[11, 0])]
    );
    assert_eq!(input, original);
}

#[test]
fn native_674_event_can_also_match_the_real_region_counter() {
    let input = snapshot(vec![row(13040, &[9, 1]), row(674, &[0, 0, 0])]);
    let plan = plan_hunt_batch(&input, version(7), event(163, 63021, 2))
        .unwrap()
        .unwrap();
    assert_eq!(plan.changed_quests(), &[674, 13040]);
    assert_eq!(
        plan.candidate_rows(),
        &[row(674, &[1, 0, 0]), row(13040, &[10, 1])]
    );
}

#[test]
fn wrong_dungeon_monster_kind_difficulty_or_consumed_fact_has_no_proposal() {
    let input = snapshot(vec![row(3520, &[1, 0]), row(674, &[0, 0, 0])]);
    let original = input.clone();
    for fact in [
        event(81, 61803, 0),
        event(80, 61804, 0),
        event(163, 63021, 1),
        VerifiedHuntCredit {
            kind: HuntKind::PassiveObject,
            ..event(80, 61803, 0)
        },
        VerifiedHuntCredit {
            unconsumed: false,
            ..event(80, 61803, 0)
        },
    ] {
        assert_eq!(plan_hunt_batch(&input, version(7), fact), Ok(None));
    }
    assert_eq!(input, original);
}

#[test]
fn cap_preserves_existing_over_goal_and_other_counts() {
    let input = snapshot(vec![row(3520, &[26, 1]), row(13041, &[0, 0])]);
    let plan = plan_hunt_batch(&input, version(7), event(80, 61803, 0))
        .unwrap()
        .unwrap();
    assert_eq!(plan.changed_quests(), &[13041]);
    assert_eq!(
        plan.candidate_rows(),
        &[row(3520, &[26, 1]), row(13041, &[1, 0])]
    );
    let capped = snapshot(vec![row(3520, &[25, 1])]);
    assert_eq!(
        plan_hunt_batch(&capped, version(7), event(80, 61803, 0)),
        Ok(None)
    );
}

#[test]
fn cannot_use_an_incomplete_filtered_mixed_or_duplicate_list() {
    let known = row(3520, &[0, 0]);
    assert_eq!(
        TrustedHuntSnapshot::new(version(7), false, &[3520], &[3520], vec![known.clone()]),
        Err(HuntBatchError::Incomplete)
    );
    assert_eq!(
        TrustedHuntSnapshot::new(version(7), true, &[3520, 674], &[3520], vec![known.clone()]),
        Err(HuntBatchError::MismatchedActiveSet)
    );
    assert_eq!(
        TrustedHuntSnapshot::new(
            version(7),
            true,
            &[3520, 674],
            &[3520, 674],
            vec![known.clone()]
        ),
        Err(HuntBatchError::MismatchedActiveSet)
    );
    assert_eq!(
        TrustedHuntSnapshot::new(
            version(7),
            true,
            &[3520, 3520],
            &[3520, 3520],
            vec![known.clone(), known.clone()],
        ),
        Err(HuntBatchError::DuplicateQuest)
    );
    assert_eq!(
        TrustedHuntSnapshot::new(
            version(7),
            true,
            &[3520, 1],
            &[3520, 1],
            vec![known.clone(), row(1, &[0, 0])],
        ),
        Err(HuntBatchError::Native(NativeHuntError::UnknownQuest))
    );
    assert_eq!(
        TrustedHuntSnapshot::new(
            version(7),
            true,
            &[3520, 2942],
            &[3520, 2942],
            vec![known, row(2942, &[0, 0])],
        ),
        Err(HuntBatchError::Native(
            NativeHuntError::DeferredCreditSource
        ))
    );
}

#[test]
fn reject_bad_saved_shape_and_ineligible_objective_before_any_batch() {
    for (invalid, error) in [
        (
            row(3520, &[0]),
            HuntBatchError::Native(NativeHuntError::InvalidShape),
        ),
        (
            row(3520, &[-1, 0]),
            HuntBatchError::Native(NativeHuntError::InvalidCounter),
        ),
        (
            HuntSnapshotRow {
                eligibility: HuntEligibility {
                    completed: true,
                    ..ELIGIBLE
                },
                ..row(3520, &[0, 0])
            },
            HuntBatchError::Ineligible,
        ),
        (
            HuntSnapshotRow {
                eligibility: HuntEligibility {
                    step_eligible: false,
                    ..ELIGIBLE
                },
                ..row(3520, &[0, 0])
            },
            HuntBatchError::Ineligible,
        ),
        (
            HuntSnapshotRow {
                eligibility: HuntEligibility {
                    accepted: false,
                    ..ELIGIBLE
                },
                ..row(3520, &[0, 0])
            },
            HuntBatchError::Ineligible,
        ),
        (
            HuntSnapshotRow {
                eligibility: HuntEligibility {
                    character_eligible: false,
                    ..ELIGIBLE
                },
                ..row(3520, &[0, 0])
            },
            HuntBatchError::Ineligible,
        ),
    ] {
        assert_eq!(
            TrustedHuntSnapshot::new(
                version(7),
                true,
                &[3520, 674],
                &[3520, 674],
                vec![invalid, row(674, &[0, 0, 0])],
            ),
            Err(error)
        );
    }
}

#[test]
fn owner_character_revision_and_impossible_event_are_checked() {
    let input = snapshot(vec![row(3520, &[0, 0])]);
    for stale in [
        version(6),
        HuntSnapshotVersion {
            owner: AccountId::new(3).unwrap(),
            ..version(7)
        },
        HuntSnapshotVersion {
            character: CharacterId::new(4).unwrap(),
            ..version(7)
        },
    ] {
        assert_eq!(
            plan_hunt_batch(&input, stale, event(80, 61803, 0)),
            Err(HuntBatchError::StaleVersion)
        );
    }
    for invalid in [
        event(80, 61803, -1),
        event(80, 61803, 5),
        event(0, 61803, 0),
        event(80, 0, 0),
    ] {
        assert_eq!(
            plan_hunt_batch(&input, version(7), invalid),
            Err(HuntBatchError::InvalidEvent)
        );
    }
}
