use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_adventure_gain_gold::*};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

fn scope() -> ChallengeGoldActorScope {
    ChallengeGoldActorScope {
        account: AdventureChallengeScope {
            realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
            owner: AccountId::new(2).unwrap(),
            revision: 3,
        },
        role: CharacterId::new(4).unwrap(),
        role_revision: 5,
        selection_generation: NonZeroU64::new(6).unwrap(),
    }
}
fn ledger() -> ObservedChallengeLedger {
    // Ordinary independent source-field examples, not a constructed account.
    // A fresh actual role may already have other account progress.
    ObservedChallengeLedger {
        counts: BTreeMap::from([(61, 1), (62, 1), (63, 1), (64, 1), (65, 1), (123, 73)]),
        finished: BTreeMap::from([(123, 123456)]),
        claimed: BTreeSet::from([123]),
        distinct: BTreeMap::from([(456, BTreeSet::from([3, 5]))]),
        daily_day: 99,
        daily_streak: 7,
        gathering_teams: BTreeMap::from([(90, BTreeSet::from([4, 8]))]),
        gathering_week: 12,
        gathering_streak: 3,
    }
}
fn observation(existing: &ObservedChallengeLedger) -> CompleteChallengeObservation<'_> {
    CompleteChallengeObservation {
        scope: scope().account,
        complete: true,
        ledger: Some(existing),
    }
}
fn fact(gold: i32) -> ObservedDungeonGoldFact {
    ObservedDungeonGoldFact {
        scope: scope(),
        source: GoldFactSource::StoryCard {
            entry: NonZeroU64::new(7).unwrap(),
        },
        gold,
        original_credit_candidate_verified: true,
        unconsumed_receipt_observed: true,
        finished_at_seconds: None,
    }
}

#[test]
fn exact_source_card_gold_counts_all_three_independently_and_keeps_other_fields() {
    assert_eq!(
        GAIN_GOLD_RULES,
        [(58, 1_000_000), (59, 3_000_000), (60, 5_000_000)]
    );
    let prior = ledger();
    // Two actual independent C# oracle runs observed different card gold.
    // Do not generate a card or treat these values as fixed rewards.
    for amount in [893, 1132] {
        let plan = plan_adventure_gain_gold(scope(), observation(&prior), fact(amount)).unwrap();
        let mut expected = prior.clone();
        for id in [58, 59, 60] {
            expected.counts.insert(id, amount);
        }
        assert_eq!(plan.scope(), scope());
        assert_eq!(plan.before(), &prior);
        assert_eq!(plan.after(), &expected);
        assert!(plan.changed());
        assert!(plan.newly_finished().is_empty());
    }
}

#[test]
fn caps_and_finish_timestamp_apply_per_rule_without_claiming_any_reward() {
    let mut prior = ledger();
    prior
        .counts
        .extend([(58, 999_900), (59, 2_999_800), (60, 4_999_700)]);
    let original = prior.clone();
    let time = 1_798_180_000;
    let plan = plan_adventure_gain_gold(
        scope(),
        observation(&prior),
        ObservedDungeonGoldFact {
            finished_at_seconds: Some(time),
            ..fact(200)
        },
    )
    .unwrap();
    let mut expected = prior.clone();
    expected
        .counts
        .extend([(58, 1_000_000), (59, 3_000_000), (60, 4_999_900)]);
    expected
        .finished
        .extend([(58, time as i32), (59, time as i32)]);
    assert_eq!(plan.after(), &expected);
    assert_eq!(plan.newly_finished(), [58, 59]);
    assert_eq!(plan.after().claimed, prior.claimed);
    assert_eq!(prior, original);
    // Hypothetical independently observed later version and distinct receipt,
    // not a claimed committed state or concurrent selected-role observation.
    let mut later = scope();
    later.account.revision += 1;
    later.role_revision += 1;
    let next = plan_adventure_gain_gold(
        later,
        CompleteChallengeObservation {
            scope: later.account,
            complete: true,
            ledger: Some(plan.after()),
        },
        ObservedDungeonGoldFact {
            scope: later,
            source: GoldFactSource::StoryCard {
                entry: NonZeroU64::new(8).unwrap(),
            },
            finished_at_seconds: Some(time + 1),
            ..fact(200)
        },
    )
    .unwrap();
    assert_eq!(next.after().finished.get(&58), Some(&(time as i32)));
    assert_eq!(next.after().finished.get(&59), Some(&(time as i32)));
    assert_eq!(next.after().finished.get(&60), Some(&(time as i32 + 1)));
    assert_eq!(next.newly_finished(), [60]);
}

#[test]
fn already_finished_and_claimed_are_not_rewritten_and_quest_gold_is_not_a_fact() {
    let mut prior = ledger();
    for (id, goal) in GAIN_GOLD_RULES {
        prior.counts.insert(id, goal);
        prior.finished.insert(id, 1234 + id);
    }
    prior.claimed.insert(60);
    let plan = plan_adventure_gain_gold(scope(), observation(&prior), fact(893)).unwrap();
    assert_eq!(plan.after(), &prior);
    assert!(!plan.changed());
    assert!(plan.newly_finished().is_empty());
    assert_eq!(
        plan_adventure_gain_gold(
            scope(),
            observation(&prior),
            ObservedDungeonGoldFact {
                source: GoldFactSource::ExplicitQuestHandIn,
                gold: 101,
                ..fact(893)
            }
        ),
        Err(GainGoldPlanError::UnsupportedSource)
    );
    let ground_zero = ObservedDungeonGoldFact {
        source: GoldFactSource::GroundPickup {
            entry: NonZeroU64::new(7).unwrap(),
            drop_key: 1,
        },
        gold: 0,
        ..fact(893)
    };
    assert_eq!(
        plan_adventure_gain_gold(scope(), observation(&prior), ground_zero)
            .unwrap()
            .after(),
        &prior
    );
}

#[test]
fn newly_finished_needs_real_valid_time_and_whole_candidate_is_discarded_on_error() {
    let mut prior = ledger();
    prior.counts.insert(59, 2_999_900);
    let original = prior.clone();
    assert_eq!(
        plan_adventure_gain_gold(scope(), observation(&prior), fact(200)),
        Err(GainGoldPlanError::MissingFinishTime)
    );
    for time in [0, -1, i64::from(i32::MAX) + 1] {
        assert_eq!(
            plan_adventure_gain_gold(
                scope(),
                observation(&prior),
                ObservedDungeonGoldFact {
                    finished_at_seconds: Some(time),
                    ..fact(200)
                }
            ),
            Err(GainGoldPlanError::InvalidFinishTime)
        );
    }
    assert_eq!(prior, original);
    prior.counts.insert(59, -1);
    assert_eq!(
        plan_adventure_gain_gold(scope(), observation(&prior), fact(200)),
        Err(GainGoldPlanError::InvalidTargetCount)
    );
}

#[test]
fn unknown_account_scope_or_receipt_cannot_become_empty_ledger_or_new_credit() {
    let prior = ledger();
    let original = prior.clone();
    let obs = observation(&prior);
    for unknown in [
        CompleteChallengeObservation {
            complete: false,
            ..obs
        },
        CompleteChallengeObservation {
            ledger: None,
            ..obs
        },
    ] {
        assert_eq!(
            plan_adventure_gain_gold(scope(), unknown, fact(893)),
            Err(GainGoldPlanError::UnknownLedger)
        );
    }
    let stale = AdventureChallengeScope {
        revision: 2,
        ..scope().account
    };
    assert_eq!(
        plan_adventure_gain_gold(
            scope(),
            CompleteChallengeObservation {
                scope: stale,
                ..obs
            },
            fact(893)
        ),
        Err(GainGoldPlanError::WrongScope)
    );
    let foreign = ChallengeGoldActorScope {
        role: CharacterId::new(9).unwrap(),
        ..scope()
    };
    assert_eq!(
        plan_adventure_gain_gold(
            scope(),
            obs,
            ObservedDungeonGoldFact {
                scope: foreign,
                ..fact(893)
            }
        ),
        Err(GainGoldPlanError::WrongScope)
    );
    for invalid in [
        ObservedDungeonGoldFact {
            original_credit_candidate_verified: false,
            ..fact(893)
        },
        ObservedDungeonGoldFact {
            unconsumed_receipt_observed: false,
            ..fact(893)
        },
    ] {
        assert_eq!(
            plan_adventure_gain_gold(scope(), obs, invalid),
            Err(GainGoldPlanError::UnverifiedReceipt)
        );
    }
    assert_eq!(
        plan_adventure_gain_gold(scope(), obs, fact(169)),
        Err(GainGoldPlanError::InvalidGold)
    );
    assert_eq!(
        plan_adventure_gain_gold(scope(), obs, fact(23_001)),
        Err(GainGoldPlanError::InvalidGold)
    );
    assert_eq!(prior, original);
}

#[test]
fn actual_normalized_csharp_ledger_card_credit_and_ordinary_handin_boundary() {
    // run51772274579/job160052237480 normalized account observation:
    // before C46, after C46 and replay have identical challenge fields.
    // This describes an oracle snapshot, not raw SQL or real account genesis.
    let before = ObservedChallengeLedger {
        counts: BTreeMap::from([
            (54, 1),
            (55, 1),
            (56, 1),
            (61, 1),
            (62, 1),
            (63, 1),
            (64, 1),
            (65, 1),
        ]),
        finished: BTreeMap::new(),
        claimed: BTreeSet::new(),
        distinct: BTreeMap::new(),
        daily_day: 0,
        daily_streak: 0,
        gathering_teams: BTreeMap::new(),
        gathering_week: 0,
        gathering_streak: 0,
    };
    let plan = plan_adventure_gain_gold(scope(), observation(&before), fact(1038)).unwrap();
    let mut after = before.clone();
    after.counts.extend([(58, 1038), (59, 1038), (60, 1038)]);
    assert_eq!(plan.after(), &after);
    assert_eq!(plan.before(), &before);
    assert!(plan.newly_finished().is_empty());
    // Observed C34 3145 and C34 4873 leave this ledger exactly unchanged,
    // even though actual 4873 character gold increases 1038 -> 1139.
    assert_eq!(
        plan_adventure_gain_gold(
            scope(),
            observation(&after),
            ObservedDungeonGoldFact {
                source: GoldFactSource::ExplicitQuestHandIn,
                gold: 101,
                ..fact(1038)
            }
        ),
        Err(GainGoldPlanError::UnsupportedSource)
    );
    assert_eq!(after.counts.get(&58), Some(&1038));
    assert_eq!(after.counts.get(&59), Some(&1038));
    assert_eq!(after.counts.get(&60), Some(&1038));
}
