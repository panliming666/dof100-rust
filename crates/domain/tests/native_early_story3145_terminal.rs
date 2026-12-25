use dof100_domain::{
    AccountId, CharacterId, native_early_story3145_run::*, native_early_story3145_terminal::*,
    native_story::StoryEntry,
};
use std::num::NonZeroU64;

fn role() -> RoleVersion {
    RoleVersion {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 12,
    }
}

fn ledger(ready: bool) -> QuestLedger<'static> {
    QuestLedger {
        role: role(),
        current_player_confirmed: true,
        original_character_eligible: true,
        accepted: &[3145],
        completed: &[],
        ready,
        remaining: if ready { 0 } else { 1 },
    }
}

fn finish_observation() -> EarlyStoryRunObservation {
    let mut run = EarlyStoryRunObservation::start(AdmissionObservation {
        entry: StoryEntry {
            account: role().owner,
            character: role().character,
            stamp: NonZeroU64::new(9).unwrap(),
        },
        quest: 3145,
        dungeon: 3,
        maze: 1,
        first_map: 76121,
        original_admission_confirmed: true,
    })
    .unwrap();
    // These are trusted synthetic observations, not accepted wire commands.
    // Earlier enemies are not required by this native ordinary target gate.
    for next in 76122..=76126 {
        let from = run.visit();
        run.observe_load(LoadObservation {
            visit: from,
            original_load_confirmed: true,
        })
        .unwrap();
        run.observe_move(MoveObservation {
            from,
            to_map: next,
            original_move_confirmed: true,
        })
        .unwrap();
    }
    run.observe_load(LoadObservation {
        visit: run.visit(),
        original_load_confirmed: true,
    })
    .unwrap();
    run.observe_combat(CombatObservation {
        visit: run.visit(),
        placement: 429,
        template: 107000903,
        original_death_confirmed: true,
    })
    .unwrap();
    run
}

fn terminal(run: &EarlyStoryRunObservation) -> TerminalObservation {
    TerminalObservation {
        visit: run.visit(),
        role: role(),
        original_end_confirmed: true,
        settlement_started: false,
        settlement_published: false,
        entered: NonZeroU64::new(100).unwrap(),
        last_story_clear_entry: None,
    }
}

#[test]
fn target_ready_and_notice_are_distinct_before_c46() {
    let run = finish_observation();
    assert!(run.current_enemy_set_observed());
    assert!(run.observed_placements(76121).next().is_none());
    let actual = terminal(&run);
    assert_eq!(
        plan_ready(&run, ledger(false), actual),
        Ok(ReadyCandidate::MaySetReady)
    );
    assert_eq!(
        plan_ready(&run, ledger(true), actual),
        Ok(ReadyCandidate::AlreadyReady)
    );
    // Original C39 ordinary clear notice does not depend on a saved ready flag.
    assert_eq!(
        plan_notice(&run, ledger(false), actual),
        Ok(SettlementCandidate::MayStartNotice)
    );
    assert_eq!(
        plan_c46(&run, ledger(true), actual),
        Err(TerminalError::NotStarted)
    );
    let started = TerminalObservation {
        settlement_started: true,
        ..actual
    };
    assert_eq!(
        plan_ready(&run, ledger(false), started),
        Err(TerminalError::AlreadyStarted)
    );
    assert_eq!(
        plan_notice(&run, ledger(true), started),
        Err(TerminalError::AlreadyStarted)
    );
    assert_eq!(
        plan_c46(&run, ledger(true), started),
        Ok(SettlementCandidate::MayPlanC46 {
            entry: actual.entered
        })
    );
    assert_eq!(
        plan_c46(&run, ledger(false), started),
        Ok(SettlementCandidate::MayPlanC46 {
            entry: actual.entered
        })
    );
    assert_eq!(
        plan_c46(
            &run,
            ledger(true),
            TerminalObservation {
                settlement_published: true,
                ..started
            }
        ),
        Err(TerminalError::AlreadyPublished)
    );
    assert_eq!(
        plan_c46(
            &run,
            ledger(true),
            TerminalObservation {
                last_story_clear_entry: Some(actual.entered),
                ..started
            }
        ),
        Err(TerminalError::AlreadyCommitted)
    );
}

#[test]
fn hand_in_uses_a_separate_real_ledger_and_original_capacity_checks() {
    assert_eq!(
        plan_hand_in(ledger(false), role(), true),
        Err(TerminalError::NotReady)
    );
    assert_eq!(
        plan_hand_in(ledger(true), role(), false),
        Err(TerminalError::HandInChecksMissing)
    );
    let ready = ledger(true);
    assert_eq!(plan_hand_in(ready, role(), true), Ok(()));
    assert_eq!(ready.accepted, [3145]);
    assert!(ready.completed.is_empty());
    let actual_completed = QuestLedger {
        accepted: &[],
        completed: &[3145],
        ..ready
    };
    assert_eq!(
        plan_hand_in(actual_completed, role(), true),
        Err(TerminalError::AlreadyCompleted)
    );
    let not_accepted = QuestLedger {
        accepted: &[],
        ..ready
    };
    assert_eq!(
        plan_hand_in(not_accepted, role(), true),
        Err(TerminalError::NotAccepted)
    );
}

#[test]
fn foreign_unconfirmed_or_inconsistent_facts_do_not_authorize_candidates() {
    let run = finish_observation();
    let actual = terminal(&run);
    let foreign = RoleVersion {
        character: CharacterId::new(8).unwrap(),
        ..role()
    };
    assert_eq!(
        plan_notice(
            &run,
            ledger(true),
            TerminalObservation {
                role: foreign,
                ..actual
            }
        ),
        Err(TerminalError::WrongRole)
    );
    let foreign_ledger = QuestLedger {
        role: foreign,
        ..ledger(true)
    };
    assert_eq!(
        plan_notice(
            &run,
            foreign_ledger,
            TerminalObservation {
                role: foreign,
                ..actual
            }
        ),
        Err(TerminalError::WrongRole)
    );
    assert_eq!(
        plan_hand_in(
            ledger(true),
            RoleVersion {
                revision: 13,
                ..role()
            },
            true
        ),
        Err(TerminalError::WrongRole)
    );
    assert_eq!(
        plan_notice(
            &run,
            ledger(true),
            TerminalObservation {
                visit: RoomVisit {
                    ordinal: 0,
                    ..actual.visit
                },
                ..actual
            }
        ),
        Err(TerminalError::WrongVisit)
    );
    assert_eq!(
        plan_notice(
            &run,
            ledger(true),
            TerminalObservation {
                original_end_confirmed: false,
                ..actual
            }
        ),
        Err(TerminalError::NotTerminal)
    );
    assert_eq!(
        plan_notice(
            &run,
            ledger(true),
            TerminalObservation {
                settlement_published: true,
                ..actual
            }
        ),
        Err(TerminalError::InvalidFlags)
    );
    assert_eq!(
        plan_ready(
            &run,
            QuestLedger {
                remaining: 0,
                ..ledger(false)
            },
            actual
        ),
        Err(TerminalError::InvalidFlags)
    );
    assert_eq!(
        plan_hand_in(
            QuestLedger {
                current_player_confirmed: false,
                ..ledger(true)
            },
            role(),
            true
        ),
        Err(TerminalError::Ineligible)
    );
}

mod exit {
    use super::*;
    use dof100_domain::{
        NativeRealmKey,
        native_dgn3_free_card::{
            NativeDgn3CardMailObservation, NativeDgn3CardObservationCompleteness,
            NativeDgn3FreeCardObservation, NativeDgn3FreeCardScope,
            NativeDgn3FreeCardSourceObservation, NativeDgn3FreeCardStateObservation,
            NativeDgn3FreeCardValue, NativeDgn3ObservedCardBagDelta,
        },
        native_dgn3_terminal_exit::{
            NativeDgn3ExitCardObservation as Card, NativeDgn3ExitClearObservation as Clear,
            NativeDgn3ExitFreeCardAttempt as Attempt, NativeDgn3ExitUnpublishedReason as Reason,
            NativeDgn3TerminalExitDisposition as D, NativeDgn3TerminalExitError as E,
            observe_native_dgn3_terminal_exit,
        },
    };

    fn realm() -> NativeRealmKey {
        NativeRealmKey::new(NonZeroU64::new(1).unwrap())
    }

    fn current(run: &EarlyStoryRunObservation, published: bool) -> TerminalObservation {
        let entered = NonZeroU64::new(639337771115529329).unwrap();
        TerminalObservation {
            settlement_started: true,
            settlement_published: published,
            entered,
            last_story_clear_entry: published.then_some(entered),
            ..terminal(run)
        }
    }

    fn pending(
        run: &EarlyStoryRunObservation,
        current: TerminalObservation,
    ) -> (
        NativeDgn3FreeCardObservation,
        NativeDgn3FreeCardStateObservation,
    ) {
        let scope = NativeDgn3FreeCardScope {
            realm: realm(),
            entry: run.visit().entry,
            map: run.visit().map,
            entry_utc_ticks: current.entered.get(),
        };
        // Actual one C46 pending draw from the independent source oracle.
        // This observation does not simulate the draw or constrain other draws.
        let reward = NativeDgn3FreeCardValue {
            item: 35903,
            gold: 1132,
        };
        let source = NativeDgn3FreeCardSourceObservation {
            scope,
            job: 9,
            raw_grow: 0,
            pre_draw_level: 5,
            reward,
            original_ordinary_card_observed: Some(true),
            base_equipment_bag_observed: Some(true),
            gold_before_clear: 0,
        };
        let state = NativeDgn3FreeCardStateObservation {
            scope,
            completeness: NativeDgn3CardObservationCompleteness::Complete,
            story_clear_entry: Some(scope.entry_utc_ticks),
            pending: Some(reward),
            reward_receipt: None,
            pending_mail_item: None,
            gold: 0,
            bag_delta: None,
            mail_observation: NativeDgn3CardMailObservation::NoneObserved,
        };
        (
            NativeDgn3FreeCardObservation::observe_pending(source, state).unwrap(),
            state,
        )
    }

    fn pending_card<'a>(
        card: &'a NativeDgn3FreeCardObservation,
        state: &'a NativeDgn3FreeCardStateObservation,
        attempt: Attempt,
    ) -> Card<'a> {
        Card::Published {
            card,
            state,
            free_card_claimed: false,
            free_card_index: None,
            attempt,
        }
    }

    #[test]
    fn terminal_notice_is_not_published_and_failed_fallback_preserves_run() {
        let run = finish_observation();
        let actual = current(&run, false);
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::NotAttempted,
                Card::NoPublishedCard,
            ),
            Ok(D::ObserveC46BeforeExit {
                entered: actual.entered
            })
        );
        // Source synthetic fallback result only; the actual full oracle
        // completed C46 explicitly before C42, not this failed-save path.
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::ObservedNotPublished,
                Card::NoPublishedCard,
            ),
            Ok(D::PreserveRunNotPublished {
                reason: Reason::ObservedFallbackNotPublished,
            })
        );
        let duplicate = TerminalObservation {
            last_story_clear_entry: Some(actual.entered),
            ..actual
        };
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                duplicate,
                Clear::NotAttempted,
                Card::NoPublishedCard,
            ),
            Ok(D::PreserveRunNotPublished {
                reason: Reason::SameEntryAlreadyCommittedUnpublished,
            })
        );
        for status in [Clear::Unknown, Clear::OutcomeUnknown] {
            let expected = if status == Clear::Unknown {
                E::Unknown
            } else {
                E::OutcomeUnknown
            };
            assert_eq!(
                observe_native_dgn3_terminal_exit(
                    realm(),
                    &run,
                    ledger(true),
                    actual,
                    status,
                    Card::NoPublishedCard,
                ),
                Err(expected)
            );
        }
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::ObservedPublished,
                Card::NoPublishedCard,
            ),
            Err(E::InconsistentObservation)
        );
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                terminal(&run),
                Clear::NotAttempted,
                Card::NoPublishedCard,
            ),
            Err(E::Terminal(TerminalError::NotStarted))
        );
    }

    #[test]
    fn known_original_published_card_can_be_observed_before_and_after_exit_claim() {
        let run = finish_observation();
        let actual = current(&run, true);
        let (card, state) = pending(&run, actual);
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::NotAttempted,
                pending_card(&card, &state, Attempt::NotAttempted),
            ),
            Ok(D::ObserveFreeCardExitOpportunity)
        );
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::ObservedPublished,
                pending_card(&card, &state, Attempt::NotAttempted),
            ),
            Ok(D::ObserveFreeCardExitOpportunity)
        );
        // C42 does not condition the return on the free-card helper's bool,
        // unlike C72; retain a descriptive deferred state, not a reward.
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::NotAttempted,
                pending_card(&card, &state, Attempt::ObservedDeferred),
            ),
            Ok(D::ObserveContinuationWithDeferredCard)
        );
        // Actual source C42 awarded item35903 to slot9 and gold1132 once.
        // A separate authoritative card observation is required here.
        let saved = NativeDgn3FreeCardStateObservation {
            pending: None,
            reward_receipt: Some(true),
            gold: 1132,
            bag_delta: Some(NativeDgn3ObservedCardBagDelta {
                slot: 9,
                item: 35903,
                before_count: 0,
                after_count: 1,
            }),
            ..state
        };
        for attempt in [Attempt::NotAttempted, Attempt::ObservedClaimed] {
            assert_eq!(
                observe_native_dgn3_terminal_exit(
                    realm(),
                    &run,
                    ledger(true),
                    actual,
                    Clear::NotAttempted,
                    Card::Published {
                        card: &card,
                        state: &saved,
                        free_card_claimed: true,
                        free_card_index: Some(1),
                        attempt,
                    },
                ),
                Ok(D::ObserveContinuationWithoutNewCard)
            );
        }
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                actual,
                Clear::NotAttempted,
                pending_card(&card, &saved, Attempt::ObservedDeferred),
            ),
            Err(E::InconsistentObservation)
        );
    }

    #[test]
    fn reject_unknown_or_conflicting_terminal_and_card_facts() {
        let run = finish_observation();
        let actual = current(&run, true);
        let (card, state) = pending(&run, actual);
        let current_card = pending_card(&card, &state, Attempt::NotAttempted);
        let invalid = [
            (
                TerminalObservation {
                    last_story_clear_entry: None,
                    ..actual
                },
                Clear::NotAttempted,
                current_card,
                E::InconsistentObservation,
            ),
            (
                actual,
                Clear::ObservedNotPublished,
                current_card,
                E::InconsistentObservation,
            ),
            (actual, Clear::NotAttempted, Card::Unknown, E::Unknown),
            (
                actual,
                Clear::NotAttempted,
                Card::NoPublishedCard,
                E::InconsistentObservation,
            ),
            (
                actual,
                Clear::NotAttempted,
                pending_card(&card, &state, Attempt::Unknown),
                E::Unknown,
            ),
            (
                actual,
                Clear::NotAttempted,
                pending_card(&card, &state, Attempt::OutcomeUnknown),
                E::OutcomeUnknown,
            ),
            (
                actual,
                Clear::NotAttempted,
                Card::Published {
                    card: &card,
                    state: &state,
                    free_card_claimed: true,
                    free_card_index: Some(0),
                    attempt: Attempt::NotAttempted,
                },
                E::InconsistentObservation,
            ),
        ];
        for (actual, clear, card, error) in invalid {
            assert_eq!(
                observe_native_dgn3_terminal_exit(realm(), &run, ledger(true), actual, clear, card,),
                Err(error)
            );
        }
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                NativeRealmKey::new(NonZeroU64::new(2).unwrap()),
                &run,
                ledger(true),
                actual,
                Clear::NotAttempted,
                current_card,
            ),
            Err(E::WrongCardScope)
        );
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(false),
                actual,
                Clear::NotAttempted,
                current_card,
            ),
            Err(E::UnsupportedLedger)
        );
        assert_eq!(
            observe_native_dgn3_terminal_exit(
                realm(),
                &run,
                ledger(true),
                TerminalObservation {
                    original_end_confirmed: false,
                    ..actual
                },
                Clear::NotAttempted,
                current_card,
            ),
            Err(E::Terminal(TerminalError::NotTerminal))
        );
    }
}
