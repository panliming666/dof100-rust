use dof100_domain::{
    AccountId, CharacterId,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_early_accept3145::{AcceptanceError, AcceptanceScope, TrustedAcceptanceSnapshot, plan},
    native_early_accept3145_stage::{EarlyAccept3145StageError, plan_with_stage},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
};

type E = EarlyAccept3145StageError;

fn scope() -> AcceptanceScope {
    AcceptanceScope {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 9,
    }
}

#[test]
fn new_acceptance_inherits_same_story_rule_as_c16_only_when_explicit() {
    let current = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[]).unwrap();
    let original = plan(&current, scope(), 3145).unwrap();
    let empty = StageManifest::default();
    // Existing exact source DGN3 route key; 90 only a synthetic operator rule.
    let configured = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 1,
        },
        required_stage: ContentStage::Level90,
    }])
    .unwrap();
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
        ContentStage::Level100,
    ] {
        let policy = ProgressionPolicy::new(stage);
        let unannotated = plan_with_stage(&current, scope(), 3145, policy, &empty);
        if stage == ContentStage::Level100 {
            assert_eq!(unannotated.unwrap(), original);
        } else {
            assert_eq!(
                unannotated,
                Err(E::StageDenied(ContentAdmission::UnknownRequirement))
            );
        }
        let explicit = plan_with_stage(&current, scope(), 3145, policy, &configured);
        if stage == ContentStage::Level86 {
            assert_eq!(explicit, Err(E::StageDenied(ContentAdmission::StageLocked)));
        } else {
            assert_eq!(explicit.unwrap(), original);
        }
    }
    assert!(current.accepted().is_empty());
    assert!(current.completed().is_empty());
}

#[test]
fn active_replay_and_existing_child_bookkeeping_are_not_new_offers() {
    let empty = StageManifest::default();
    for accepted in [&[3145][..], &[3146, 8736, 3145][..]] {
        // Second list is the original pure test's abstract ledger, not a
        // claim of playable role state or previous actual completion.
        let current = TrustedAcceptanceSnapshot::new(scope(), true, true, accepted, &[]).unwrap();
        let original = plan(&current, scope(), 3145).unwrap();
        assert!(!original.appended_requested_quest());
        for stage in [
            ContentStage::Level86,
            ContentStage::Level90,
            ContentStage::Level95,
            ContentStage::Level100,
        ] {
            assert_eq!(
                plan_with_stage(
                    &current,
                    scope(),
                    3145,
                    ProgressionPolicy::new(stage),
                    &empty
                )
                .unwrap(),
                original
            );
        }
        assert_eq!(
            current
                .accepted()
                .iter()
                .map(|&id| u32::from(id))
                .collect::<Vec<_>>(),
            accepted
        );
    }
}

#[test]
fn original_errors_precede_unknown_stage_gate_and_no_other_story_rule_substitutes() {
    let eligible = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[]).unwrap();
    let denied = TrustedAcceptanceSnapshot::new(scope(), true, false, &[], &[]).unwrap();
    let completed = TrustedAcceptanceSnapshot::new(scope(), true, true, &[], &[3145]).unwrap();
    let other = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::Story {
            quest: 3581,
            dungeon: 91,
            maze: 0,
        },
        required_stage: ContentStage::Level86,
    }])
    .unwrap();
    for (snapshot, expected, requested, error) in [
        (&eligible, scope(), 4873, AcceptanceError::UnsupportedQuest),
        (&denied, scope(), 3145, AcceptanceError::Ineligible),
        (&completed, scope(), 3145, AcceptanceError::Completed),
        (
            &eligible,
            AcceptanceScope {
                revision: 10,
                ..scope()
            },
            3145,
            AcceptanceError::WrongScope,
        ),
    ] {
        for stage in [ContentStage::Level86, ContentStage::Level100] {
            assert_eq!(
                plan_with_stage(
                    snapshot,
                    expected,
                    requested,
                    ProgressionPolicy::new(stage),
                    &other
                ),
                Err(E::Original(error))
            );
        }
    }
    assert_eq!(
        plan_with_stage(
            &eligible,
            scope(),
            3145,
            ProgressionPolicy::new(ContentStage::Level86),
            &other
        ),
        Err(E::StageDenied(ContentAdmission::UnknownRequirement))
    );
}
