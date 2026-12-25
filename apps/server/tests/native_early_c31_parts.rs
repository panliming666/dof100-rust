use dof100_server::native_early_c31_parts::{EarlyC31PartKind, PreparedEarlyC31Parts};

#[test]
fn original_c31_parts_match_source_and_actual_first_replay_order() {
    let first =
        PreparedEarlyC31Parts::from_observed_active_3145(true, &[3145], &[], false).unwrap();
    assert_eq!(first.kind(), EarlyC31PartKind::IncompleteFirstAcceptance);
    let rows: Vec<_> = first
        .parts()
        .iter()
        .map(|p| (p.key().class, p.key().opcode, p.body()))
        .collect();
    assert_eq!(
        rows,
        [
            (1, 31, &[1, 0x49, 0x0c, 1, 0, 0, 0, 0][..]),
            (0, 345, &[0; 20][..]),
            (0, 561, &[1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0][..]),
        ]
    );
    let replay =
        PreparedEarlyC31Parts::from_observed_active_3145(false, &[3145], &[], false).unwrap();
    assert_eq!(replay.kind(), EarlyC31PartKind::ActiveReplayAckOnly);
    assert_eq!(replay.parts(), &first.parts()[..1]);
}

#[test]
fn unrelated_or_unknown_ledger_never_prepares_first_acceptance() {
    for (accepted, completed, ready) in [
        (&[][..], &[][..], false),
        (&[4873][..], &[][..], false),
        (&[3145, 4873][..], &[][..], false),
        (&[3145][..], &[3145][..], false),
        (&[3145][..], &[][..], true),
    ] {
        assert!(
            PreparedEarlyC31Parts::from_observed_active_3145(true, accepted, completed, ready)
                .is_err()
        );
    }
    let reject = PreparedEarlyC31Parts::from_observed_known_rejection().unwrap();
    assert_eq!(reject.kind(), EarlyC31PartKind::KnownRejection);
    assert_eq!(reject.parts()[0].body(), &[0, 20, 0]);
}

#[test]
fn exact_original_five_parts_require_complete_independent_current_catalog_observation() {
    use dof100_domain::{
        AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::TownRewardScope,
    };
    use dof100_server::{
        native_completed_quest342::EffectiveCompletionSnapshot,
        native_early_c31_parts::ObservedFirstC31Availability,
    };
    use std::num::NonZeroU64;

    let scope = TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(1).unwrap(),
        role_revision: 25,
        selection_generation: NonZeroU64::MIN,
    };
    let completion = EffectiveCompletionSnapshot {
        scope,
        complete: true,
        current_player: true,
        effective_completed: &[],
        faction_answers: &[],
    };
    let availability = ObservedFirstC31Availability {
        scope,
        current_player: true,
        complete_original_availability: true,
        current_level: 2,
        available_ids: Some(&[3145]),
    };
    let prefix =
        PreparedEarlyC31Parts::from_observed_active_3145(true, &[3145], &[], false).unwrap();
    let complete = prefix
        .complete_first_acceptance(scope, completion, availability)
        .unwrap();
    assert_eq!(complete.kind(), EarlyC31PartKind::CompleteFirstAcceptance);
    assert_eq!(prefix.kind(), EarlyC31PartKind::IncompleteFirstAcceptance);
    assert_eq!(prefix.parts().len(), 3);
    assert_eq!(complete.parts()[..3], prefix.parts()[..]);
    let frames: Vec<_> = complete
        .parts()
        .iter()
        .map(|p| {
            (
                p.key().class,
                p.key().opcode,
                p.compressed(),
                p.body().len(),
            )
        })
        .collect();
    assert_eq!(
        frames,
        [
            (1, 31, false, 8),
            (0, 345, false, 20),
            (0, 561, false, 10),
            (0, 342, true, 55),
            (0, 21, false, 13)
        ]
    );
    // Independent exact C# actual log160034460412 bytes; not generated.
    let raw = complete.parts()[3].body();
    let actual_hex = raw.iter().map(|b| format!("{b:02X}")).collect::<String>();
    assert_eq!(
        actual_hex,
        "789CEDC1310100000C02202359CEFE2BB113E80200000000000000000000000000000000000000000000000000000000902F0703B700A6"
    );
    assert_eq!(
        complete.parts()[4].body(),
        &[
            0x09, 0, 0, 0, 0x08, 0x15, 0x10, 0x02, 0x18, 0x02, 0x20, 0xc9, 0x18
        ]
    );
    for bad in [
        ObservedFirstC31Availability {
            available_ids: None,
            ..availability
        },
        ObservedFirstC31Availability {
            available_ids: Some(&[]),
            ..availability
        },
        ObservedFirstC31Availability {
            available_ids: Some(&[3145, 4873]),
            ..availability
        },
        ObservedFirstC31Availability {
            complete_original_availability: false,
            ..availability
        },
        ObservedFirstC31Availability {
            scope: TownRewardScope {
                role_revision: 24,
                ..scope
            },
            ..availability
        },
    ] {
        assert!(
            prefix
                .complete_first_acceptance(scope, completion, bad)
                .is_err()
        );
    }
    for bad in [
        EffectiveCompletionSnapshot {
            complete: false,
            ..completion
        },
        EffectiveCompletionSnapshot {
            effective_completed: &[3145],
            ..completion
        },
        EffectiveCompletionSnapshot {
            effective_completed: &[30000],
            ..completion
        },
    ] {
        assert!(
            prefix
                .complete_first_acceptance(scope, bad, availability)
                .is_err()
        );
    }
}
