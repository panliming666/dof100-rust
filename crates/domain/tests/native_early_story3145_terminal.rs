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
