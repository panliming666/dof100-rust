use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::TownRewardScope,
};
use dof100_server::{
    native_completed_quest342::EffectiveCompletionSnapshot,
    native_early_completed_snapshot_parts::{
        EarlyCompletedQuestSnapshotKind, ObservedEarlyCompletedQuestState,
        PreparedEarlyCompletedQuestSnapshot,
    },
};
use std::num::NonZeroU64;

fn scope() -> TownRewardScope {
    TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(1).unwrap(),
        role_revision: 99,
        selection_generation: NonZeroU64::MIN,
    }
}

fn state<'a>(
    scope: TownRewardScope,
    completed: &'a [u32],
    available: &'a [u32],
) -> ObservedEarlyCompletedQuestState<'a> {
    ObservedEarlyCompletedQuestState {
        scope,
        current_player: true,
        tutorial_finished: true,
        level: 6,
        job: 9,
        growth: 0,
        complete_accepted_observation: true,
        raw_accepted: &[],
        effective_accepted: &[],
        raw_completed: completed,
        complete_original_availability: true,
        available_ids: Some(available),
    }
}

fn completion<'a>(scope: TownRewardScope, completed: &'a [u32]) -> EffectiveCompletionSnapshot<'a> {
    EffectiveCompletionSnapshot {
        scope,
        complete: true,
        current_player: true,
        effective_completed: completed,
        faction_answers: &[],
    }
}

#[test]
fn exact_actual_post_3145_and_4873_quest_snapshot_bytes_and_compression() {
    let expected_scope = scope();
    // Original C# actual raw bodies and decoded flags, log160034460412.
    // The synthetic revision/scope here is descriptive, not a real receipt.
    let cases = [
        (
            EarlyCompletedQuestSnapshotKind::After3145,
            &[3145][..],
            &[4873][..],
            "789CEDD0310100000803A0D9C872F6B7808F3F44A0270000007F250D00000000000000000000000000000000000000000000000000C869016C9E00A7",
            &[
                0x09, 0, 0, 0, 0x08, 0x15, 0x10, 0x06, 0x18, 0x06, 0x20, 0x89, 0x26,
            ][..],
        ),
        (
            EarlyCompletedQuestSnapshotKind::After4873,
            &[3145, 4873][..],
            &[3146][..],
            "789CEDD5310D000008C030708439FCA3818784A495B067D5010000B097A201F0907F010000000000000000000000000000000000000000000000C48501CEC500A8",
            &[
                0x09, 0, 0, 0, 0x08, 0x15, 0x10, 0x06, 0x18, 0x06, 0x20, 0xca, 0x18,
            ][..],
        ),
    ];
    for (kind, completed, available, expected_zlib, expected_n21) in cases {
        let prepared = PreparedEarlyCompletedQuestSnapshot::new(
            expected_scope,
            state(expected_scope, completed, available),
            completion(expected_scope, completed),
        )
        .unwrap();
        assert_eq!(prepared.scope(), expected_scope);
        assert_eq!(prepared.kind(), kind);
        let parts = prepared.ordered_parts();
        assert_eq!(
            parts.map(|(key, compressed, _)| (key.class, key.opcode, compressed)),
            [(0, 561, false), (0, 342, true), (0, 21, false)]
        );
        assert_eq!(parts[0].2, &[0; 4]);
        assert_eq!(
            parts[1]
                .2
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<String>(),
            expected_zlib
        );
        assert_eq!(parts[2].2, expected_n21);
    }
}

#[test]
fn incomplete_or_wrong_scope_ledger_and_available_list_are_never_defaulted() {
    let expected = scope();
    let good = state(expected, &[3145], &[4873]);
    let saved = completion(expected, &[3145]);
    for bad in [
        ObservedEarlyCompletedQuestState {
            scope: TownRewardScope {
                role_revision: 98,
                ..expected
            },
            ..good
        },
        ObservedEarlyCompletedQuestState {
            complete_accepted_observation: false,
            ..good
        },
        ObservedEarlyCompletedQuestState {
            raw_accepted: &[4873],
            ..good
        },
        ObservedEarlyCompletedQuestState {
            effective_accepted: &[4873],
            ..good
        },
        ObservedEarlyCompletedQuestState {
            raw_completed: &[3145, 4873],
            ..good
        },
        ObservedEarlyCompletedQuestState {
            available_ids: None,
            ..good
        },
        ObservedEarlyCompletedQuestState {
            available_ids: Some(&[3146]),
            ..good
        },
        ObservedEarlyCompletedQuestState {
            complete_original_availability: false,
            ..good
        },
        ObservedEarlyCompletedQuestState { level: 5, ..good },
        ObservedEarlyCompletedQuestState { job: 10, ..good },
        ObservedEarlyCompletedQuestState {
            current_player: false,
            ..good
        },
    ] {
        assert!(PreparedEarlyCompletedQuestSnapshot::new(expected, bad, saved).is_err());
    }
    for bad in [
        EffectiveCompletionSnapshot {
            complete: false,
            ..saved
        },
        EffectiveCompletionSnapshot {
            effective_completed: &[],
            ..saved
        },
        EffectiveCompletionSnapshot {
            effective_completed: &[3145, 30000],
            ..saved
        },
        EffectiveCompletionSnapshot {
            effective_completed: &[3145, 3145],
            ..saved
        },
        EffectiveCompletionSnapshot {
            scope: TownRewardScope {
                selection_generation: NonZeroU64::new(2).unwrap(),
                ..expected
            },
            ..saved
        },
    ] {
        assert!(PreparedEarlyCompletedQuestSnapshot::new(expected, good, bad).is_err());
    }
}
