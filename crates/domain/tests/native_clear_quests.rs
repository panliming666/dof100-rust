use dof100_domain::{
    AccountId, CharacterId, FatigueDay,
    native_clear_quests::{
        ClearError, ClearProgress, ClearSettlement, ClearSnapshot, DailyHistory, Outcome,
        RaidFinality, definition, definitions, plan_active_clears, plan_clear,
    },
};
use std::num::NonZeroU64;

fn run() -> ClearSettlement {
    ClearSettlement {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        run: NonZeroU64::new(3).unwrap(),
        dungeon: 9607,
        difficulty: 0,
        settled: true,
        raid: RaidFinality::NotVerifiedFinal,
    }
}

fn progress(quest: u16) -> ClearProgress {
    ClearProgress {
        quest,
        saved_count: 0,
        character_eligible: true,
        parent_order_valid: true,
        requirement_quest: quest,
        requirements_met: true,
        daily: DailyHistory::Never,
        outcome: Outcome::NotProvided,
    }
}

fn snapshot<'a>(active: &'a [u16], progress: &'a [ClearProgress]) -> ClearSnapshot<'a> {
    ClearSnapshot {
        owner: run().owner,
        character: run().character,
        active,
        completed: &[],
        counted_runs: &[],
        progress,
        today: FatigueDay::from_ordinal(100),
    }
}

#[test]
fn exact_catalog_counts_and_scope() {
    assert_eq!(definitions().len(), 192);
    assert_eq!(definitions().iter().filter(|d| d.percent != 0).count(), 151);
    assert_eq!(definitions().iter().filter(|d| d.once_per_day).count(), 2);
    assert_eq!(definitions().iter().filter(|d| d.raid != 0).count(), 5);
    let mut ids = std::collections::BTreeSet::new();
    for d in definitions() {
        assert!(ids.insert(d.quest));
        assert!(!d.dungeons.is_empty());
        assert!(d.count > 0);
        for &(dungeon, difficulty) in d.dungeons {
            assert!(d.applies_to(dungeon, difficulty));
        }
    }
    for id in [0, 8886, 2102, 2104, 2105, 2108, 2111, 20624] {
        assert_eq!(definition(id), None);
    }
    let d = definition(2929).unwrap();
    assert_eq!(d.dungeons.len(), 100);
    assert_eq!(d.remaining(-5), 1);
    assert_eq!(d.remaining(200), 0);
    assert!(d.applies_to(5115, 0));
    assert!(d.applies_to(5214, 0));
    assert!(!d.applies_to(5215, 0));
    let difficulty = definition(12735).unwrap();
    assert!(!difficulty.applies_to(144, 0));
    assert!(difficulty.applies_to(144, 1));
}

#[test]
fn daily_only_once_and_clock_rollback_does_not_credit() {
    let p = progress(13200);
    for day in [
        DailyHistory::Never,
        DailyHistory::Recorded(FatigueDay::from_ordinal(99)),
    ] {
        let ps = [ClearProgress {
            daily: day,
            saved_count: 3,
            ..p
        }];
        let result = plan_clear(snapshot(&[13200], &ps), run(), 13200)
            .unwrap()
            .unwrap();
        assert_eq!(
            (result.count, result.remaining, result.day),
            (4, 1, Some(FatigueDay::from_ordinal(100)))
        );
    }
    for n in [100, 101] {
        let ps = [ClearProgress {
            daily: DailyHistory::Recorded(FatigueDay::from_ordinal(n)),
            ..p
        }];
        assert_eq!(plan_clear(snapshot(&[13200], &ps), run(), 13200), Ok(None));
    }
    let ps = [ClearProgress {
        daily: DailyHistory::Unknown,
        ..p
    }];
    assert_eq!(
        plan_clear(snapshot(&[13200], &ps), run(), 13200),
        Err(ClearError::UnknownDailyHistory)
    );
}

#[test]
fn legitimate_settlement_identity_replay_and_eligibility() {
    let ps = [progress(13200)];
    let s = snapshot(&[13200], &ps);
    let r = run();
    assert_eq!(
        plan_clear(
            s,
            ClearSettlement {
                settled: false,
                ..r
            },
            13200
        ),
        Err(ClearError::UnverifiedSettlement)
    );
    assert_eq!(
        plan_clear(
            s,
            ClearSettlement {
                owner: AccountId::new(9).unwrap(),
                ..r
            },
            13200
        ),
        Err(ClearError::WrongCharacter)
    );
    assert_eq!(
        plan_clear(s, ClearSettlement { dungeon: 9608, ..r }, 13200),
        Err(ClearError::WrongDungeon)
    );
    assert_eq!(
        plan_clear(
            ClearSnapshot {
                counted_runs: &[r.run],
                ..s
            },
            r,
            13200
        ),
        Err(ClearError::RepeatedRun)
    );
    assert_eq!(
        plan_clear(
            ClearSnapshot {
                completed: &[13200],
                ..s
            },
            r,
            13200
        ),
        Err(ClearError::Ineligible)
    );
    assert_eq!(
        plan_clear(ClearSnapshot { active: &[], ..s }, r, 13200),
        Err(ClearError::Ineligible)
    );
    assert_eq!(
        plan_clear(ClearSnapshot { progress: &[], ..s }, r, 13200),
        Err(ClearError::MissingProgress)
    );
    assert_eq!(
        plan_clear(
            ClearSnapshot {
                progress: &[ps[0], ps[0]],
                ..s
            },
            r,
            13200
        ),
        Err(ClearError::AmbiguousProgress)
    );
    for p in [
        ClearProgress {
            parent_order_valid: false,
            ..ps[0]
        },
        ClearProgress {
            character_eligible: false,
            ..ps[0]
        },
    ] {
        assert_eq!(
            plan_clear(
                ClearSnapshot {
                    progress: &[p],
                    ..s
                },
                r,
                13200
            ),
            Err(ClearError::Ineligible)
        );
    }
}

#[test]
fn probability_metadata_never_assumes_a_hit() {
    let def = definition(9000).unwrap();
    assert_eq!(def.percent, 5);
    let r = ClearSettlement {
        dungeon: 100000151,
        ..run()
    };
    for (outcome, expected) in [
        (Outcome::NotProvided, Err(ClearError::UnknownOutcome)),
        (Outcome::VerifiedMiss, Ok(None)),
    ] {
        let ps = [ClearProgress {
            outcome,
            ..progress(9000)
        }];
        assert_eq!(plan_clear(snapshot(&[9000], &ps), r, 9000), expected);
    }
    let ps = [ClearProgress {
        outcome: Outcome::VerifiedHit,
        ..progress(9000)
    }];
    assert_eq!(
        plan_clear(snapshot(&[9000], &ps), r, 9000)
            .unwrap()
            .unwrap()
            .count,
        1
    );
    let full = [ClearProgress {
        saved_count: 3,
        ..ps[0]
    }];
    assert_eq!(plan_clear(snapshot(&[9000], &full), r, 9000), Ok(None));
}

#[test]
fn raid_requires_native_finality_matching_mode_and_chaos() {
    let r = ClearSettlement {
        dungeon: 100000411,
        ..run()
    };
    let p = ClearProgress {
        requirement_quest: 8736,
        ..progress(8743)
    };
    let ps = [p];
    let s = snapshot(&[8736, 8743], &ps);
    assert_eq!(plan_clear(s, r, 8743), Err(ClearError::InvalidRaidResult));
    let final_result = ClearSettlement {
        raid: RaidFinality::SiroccoCompleted,
        ..r
    };
    assert_eq!(
        plan_clear(s, final_result, 8743)
            .unwrap()
            .unwrap()
            .remaining,
        11
    );
    assert_eq!(
        plan_clear(
            ClearSnapshot {
                active: &[8743],
                ..s
            },
            final_result,
            8743
        ),
        Err(ClearError::Ineligible)
    );
    let wrong_req = [ClearProgress {
        requirement_quest: 8743,
        ..p
    }];
    assert_eq!(
        plan_clear(
            ClearSnapshot {
                progress: &wrong_req,
                ..s
            },
            final_result,
            8743
        ),
        Err(ClearError::Ineligible)
    );

    let ps = [progress(12435)];
    let s = snapshot(&[12435], &ps);
    let r = ClearSettlement {
        dungeon: 100000612,
        ..run()
    };
    for raid in [
        RaidFinality::NotVerifiedFinal,
        RaidFinality::SiroccoCompleted,
        RaidFinality::OzmaCompleted { chaos: 0 },
    ] {
        assert_eq!(
            plan_clear(s, ClearSettlement { raid, ..r }, 12435),
            Err(ClearError::InvalidRaidResult)
        );
    }
    assert_eq!(
        plan_clear(
            s,
            ClearSettlement {
                raid: RaidFinality::OzmaCompleted { chaos: 1 },
                ..r
            },
            12435
        )
        .unwrap()
        .unwrap()
        .count,
        1
    );
}

#[test]
fn batch_deduplicates_active_without_claiming_unrelated_tasks() {
    let ps = [progress(12735), progress(12786)];
    let s = snapshot(&[12735, 3868, 12735, 12786, 8886], &ps);
    let r = ClearSettlement {
        dungeon: 144,
        difficulty: 1,
        ..run()
    };
    let reports = plan_active_clears(s, r);
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0].0, 12735);
    assert_eq!(reports[1].0, 12786);
    assert!(
        reports
            .iter()
            .all(|(_, result)| matches!(result, Ok(Some(p)) if p.count == 1))
    );
}
