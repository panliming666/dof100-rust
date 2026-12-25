use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::TownRewardScope,
};
use dof100_server::native_early_quest561::*;
use dof100_wire::{ACTIVE_QUEST561_KEY, ActiveQuest561};
use std::num::NonZeroU64;

fn scope(revision: u64) -> TownRewardScope {
    TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        character: CharacterId::new(3).unwrap(),
        role_revision: revision,
        selection_generation: NonZeroU64::new(4).unwrap(),
    }
}

fn ledger<'a>(
    revision: u64,
    accepted: &'a [u32],
    completed: &'a [u32],
    objective: Option<SavedEarlyObjective>,
) -> EarlyQuestLedger<'a> {
    EarlyQuestLedger {
        scope: scope(revision),
        complete: true,
        current_player: true,
        original_character_eligible: true,
        tutorial_finished: true,
        job: 9,
        growth: 0,
        raw_accepted: accepted,
        effective_accepted: accepted,
        effective_completed: completed,
        readiness: objective.map(|objective| SavedEarlyReadiness {
            scope: scope(revision),
            objective,
        }),
    }
}

#[test]
fn original_complete_early_chain_projects_persisted_one_zero_and_empty() {
    // Independently observed snapshots, NOT a simulated write or receipt.
    let states = [
        (ledger(25, &[], &[], None), vec![0, 0, 0, 0]),
        (
            ledger(
                26,
                &[3145],
                &[],
                Some(SavedEarlyObjective::Story3145 {
                    wisdom_ready: false,
                }),
            ),
            vec![1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0],
        ),
        (
            ledger(
                27,
                &[3145],
                &[],
                Some(SavedEarlyObjective::Story3145 { wisdom_ready: true }),
            ),
            vec![1, 0, 0, 0, 0x49, 0x0c, 0, 0, 0, 0],
        ),
        (ledger(28, &[], &[3145], None), vec![0, 0, 0, 0]),
        (
            ledger(
                29,
                &[4873],
                &[3145],
                Some(SavedEarlyObjective::Npc4873 {
                    dialogue_ready: false,
                }),
            ),
            vec![1, 0, 0, 0, 0x09, 0x13, 1, 0, 0, 0],
        ),
        (
            ledger(
                30,
                &[4873],
                &[3145],
                Some(SavedEarlyObjective::Npc4873 {
                    dialogue_ready: true,
                }),
            ),
            vec![1, 0, 0, 0, 0x09, 0x13, 0, 0, 0, 0],
        ),
        (ledger(31, &[], &[3145, 4873], None), vec![0, 0, 0, 0]),
    ];
    for (state, golden) in states {
        let packet = project_early_n561(state, state.scope).unwrap();
        assert_eq!(packet.encode(), golden);
        assert_eq!(
            ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &golden).unwrap(),
            packet
        );
        // Re-observing the same persisted state has no side effect.
        assert_eq!(project_early_n561(state, state.scope).unwrap(), packet);
    }
}

#[test]
fn mismatched_scope_or_readiness_cannot_project_current_view() {
    let state = ledger(
        27,
        &[3145],
        &[],
        Some(SavedEarlyObjective::Story3145 { wisdom_ready: true }),
    );
    let mut changed_scope = scope(27);
    changed_scope.selection_generation = NonZeroU64::new(5).unwrap();
    for wrong in [
        scope(26),
        changed_scope,
        TownRewardScope {
            owner: AccountId::new(8).unwrap(),
            ..state.scope
        },
        TownRewardScope {
            character: CharacterId::new(8).unwrap(),
            ..state.scope
        },
        TownRewardScope {
            realm: NativeRealmKey::new(NonZeroU64::new(8).unwrap()),
            ..state.scope
        },
    ] {
        assert_eq!(
            project_early_n561(state, wrong),
            Err(EarlyQuest561Error::WrongScope)
        );
    }
    let stale_readiness = EarlyQuestLedger {
        readiness: Some(SavedEarlyReadiness {
            scope: scope(26),
            ..state.readiness.unwrap()
        }),
        ..state
    };
    assert_eq!(
        project_early_n561(stale_readiness, state.scope),
        Err(EarlyQuest561Error::WrongScope)
    );
    assert_eq!(
        project_early_n561(
            EarlyQuestLedger {
                readiness: None,
                ..state
            },
            state.scope
        ),
        Err(EarlyQuest561Error::MissingReadiness)
    );
    let wrong_kind = EarlyQuestLedger {
        readiness: Some(SavedEarlyReadiness {
            scope: state.scope,
            objective: SavedEarlyObjective::Npc4873 {
                dialogue_ready: true,
            },
        }),
        ..state
    };
    assert_eq!(
        project_early_n561(wrong_kind, state.scope),
        Err(EarlyQuest561Error::WrongObjective)
    );
}

#[test]
fn incomplete_or_mixed_lists_do_not_make_an_empty_or_partial_packet() {
    let empty = ledger(25, &[], &[], None);
    for state in [
        EarlyQuestLedger {
            complete: false,
            ..empty
        },
        EarlyQuestLedger {
            current_player: false,
            ..empty
        },
        EarlyQuestLedger {
            original_character_eligible: false,
            ..empty
        },
        EarlyQuestLedger {
            tutorial_finished: false,
            ..empty
        },
        EarlyQuestLedger { job: 10, ..empty },
        EarlyQuestLedger { growth: 1, ..empty },
        ledger(25, &[3145, 4873], &[], None),
        ledger(25, &[3145, 3145], &[], None),
        ledger(25, &[9999], &[], None),
        EarlyQuestLedger {
            raw_accepted: &[3145],
            ..empty
        },
    ] {
        assert_eq!(
            project_early_n561(state, state.scope),
            Err(EarlyQuest561Error::UnknownOrUnsupported)
        );
    }
}

#[test]
fn completed_conflicts_and_leftover_ready_are_not_valid_early_states() {
    for state in [
        ledger(25, &[3145], &[3145], None),
        ledger(25, &[4873], &[3145, 4873], None),
        ledger(25, &[4873], &[], None),
        ledger(25, &[], &[4873], None),
        ledger(25, &[], &[3145, 3145], None),
        ledger(25, &[], &[0], None),
        ledger(
            25,
            &[],
            &[3145],
            Some(SavedEarlyObjective::Story3145 { wisdom_ready: true }),
        ),
    ] {
        assert_eq!(
            project_early_n561(state, state.scope),
            Err(EarlyQuest561Error::InconsistentLedger)
        );
    }
}
