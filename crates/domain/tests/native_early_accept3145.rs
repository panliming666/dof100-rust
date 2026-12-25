use dof100_domain::{AccountId, CharacterId, native_early_accept3145::*};

fn scope() -> AcceptanceScope {
    AcceptanceScope {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 9,
    }
}

#[test]
fn new_request_is_a_dry_run_and_existing_request_is_unchanged() {
    let empty = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[]).unwrap();
    let proposed = plan(&empty, scope(), 3145).unwrap();
    assert_eq!(proposed.scope(), scope());
    assert_eq!(proposed.accepted_candidate(), [3145]);
    assert!(proposed.appended_requested_quest());
    assert!(proposed.appended_children().is_empty());
    assert!(proposed.changed());
    assert!(empty.accepted().is_empty());
    assert!(empty.completed().is_empty());

    // A new external observation, not proof of actual prior commit.
    let existing = TrustedAcceptanceSnapshot::new(scope(), true, true, &[3145], &[]).unwrap();
    let replay = plan(&existing, scope(), 3145).unwrap();
    assert_eq!(replay.accepted_candidate(), [3145]);
    assert!(!replay.appended_requested_quest());
    assert!(!replay.changed());
}

#[test]
fn candidate_preserves_raw_order_and_reuses_existing_child_algorithm() {
    // Abstract ledger vectors solely to test the original AddNextSteps order.
    // This does not attest a playable role, level, acceptance or reward.
    let existing =
        TrustedAcceptanceSnapshot::new(scope(), true, true, &[3146, 8736, 3145], &[]).unwrap();
    let updated = plan(&existing, scope(), 3145).unwrap();
    assert!(!updated.appended_requested_quest());
    assert_eq!(
        updated.appended_children(),
        [8737, 8738, 8739, 8740, 8741, 8742, 8743, 3157]
    );
    assert_eq!(
        updated.accepted_candidate(),
        [
            3146, 8736, 3145, 8737, 8738, 8739, 8740, 8741, 8742, 8743, 3157
        ]
    );
    assert_eq!(existing.accepted(), [3146, 8736, 3145]);
    assert!(existing.completed().is_empty());
    assert!(updated.changed());
}

#[test]
fn incomplete_contradictory_ineligible_or_foreign_authority_is_refused() {
    assert_eq!(
        TrustedAcceptanceSnapshot::new(scope(), false, true, &[], &[]),
        Err(AcceptanceError::IncompleteLedger)
    );
    for (active, done) in [
        (&[3145, 3145][..], &[][..]),
        (&[3145][..], &[3145][..]),
        (&[0][..], &[][..]),
        (&[65536][..], &[][..]),
        (&[][..], &[3145, 3145][..]),
    ] {
        assert_eq!(
            TrustedAcceptanceSnapshot::new(scope(), true, true, active, done),
            Err(AcceptanceError::InvalidLedger)
        );
    }
    let completed = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[3145]).unwrap();
    assert_eq!(
        plan(&completed, scope(), 3145),
        Err(AcceptanceError::Completed)
    );
    let denied = TrustedAcceptanceSnapshot::new(scope(), true, false, &[], &[]).unwrap();
    assert_eq!(
        plan(&denied, scope(), 3145),
        Err(AcceptanceError::Ineligible)
    );
    let normal = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[]).unwrap();
    assert_eq!(
        plan(&normal, scope(), 4873),
        Err(AcceptanceError::UnsupportedQuest)
    );
    for foreign in [
        AcceptanceScope {
            owner: AccountId::new(8).unwrap(),
            ..scope()
        },
        AcceptanceScope {
            character: CharacterId::new(8).unwrap(),
            ..scope()
        },
        AcceptanceScope {
            revision: 10,
            ..scope()
        },
    ] {
        assert_eq!(
            plan(&normal, foreign, 3145),
            Err(AcceptanceError::WrongScope)
        );
    }
}
