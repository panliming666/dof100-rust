use dof100_domain::{
    AccountId, CharacterId,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_early_quest_offer_stage::{EarlyQuestOfferStageError, offer_with_stage},
    native_early_quest4873::{Offer, QuestError, QuestScope, QuestSnapshot, offer},
    native_stage_manifest::{StageContentKey, StageManifest, StageManifestError, StageRule},
};

type E = EarlyQuestOfferStageError;
const KEY: StageContentKey = StageContentKey::QuestOffer { quest: 4873 };

fn scope() -> QuestScope {
    QuestScope {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 5,
    }
}

fn snapshot<'a>(accepted: &'a [u16], completed: &'a [u16]) -> QuestSnapshot<'a> {
    QuestSnapshot {
        scope: scope(),
        selected: true,
        ordinary_eligible: true,
        level: 2,
        accepted,
        completed,
        ready: false,
    }
}

#[test]
fn only_source_known_4873_new_offer_can_be_configured() {
    assert!(KEY.is_source_known());
    for quest in [0, 3145, 4872, 4874, 3156, u16::MAX] {
        let key = StageContentKey::QuestOffer { quest };
        assert!(!key.is_source_known());
        assert_eq!(
            StageManifest::from_server_config(&[StageRule {
                key,
                required_stage: ContentStage::Level90,
            }]),
            Err(StageManifestError::UnknownSourceKey(key))
        );
    }
}

#[test]
fn exact_default_and_explicit_new_offer_stage_preserve_existing_replay() {
    let fresh = snapshot(&[], &[3145]);
    // Existing active quest does not repeat original new-offer requirements.
    let active = snapshot(&[4873], &[3156]);
    let empty = StageManifest::default();
    // Explicit synthetic operator policy, not historical availability.
    let configured = StageManifest::from_server_config(&[StageRule {
        key: KEY,
        required_stage: ContentStage::Level90,
    }])
    .unwrap();
    assert_eq!(offer(fresh, scope()), Ok(Offer::EligibleNew));
    assert_eq!(offer(active, scope()), Ok(Offer::AlreadyAccepted));
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
        ContentStage::Level100,
    ] {
        let policy = ProgressionPolicy::new(stage);
        let missing = offer_with_stage(fresh, scope(), policy, &empty);
        if stage == ContentStage::Level100 {
            assert_eq!(missing, offer(fresh, scope()).map_err(E::Original));
        } else {
            assert_eq!(
                missing,
                Err(E::StageDenied(ContentAdmission::UnknownRequirement))
            );
        }
        let chosen = offer_with_stage(fresh, scope(), policy, &configured);
        if stage == ContentStage::Level86 {
            assert_eq!(chosen, Err(E::StageDenied(ContentAdmission::StageLocked)));
        } else {
            assert_eq!(chosen, Ok(Offer::EligibleNew));
        }
        for manifest in [&empty, &configured] {
            assert_eq!(
                offer_with_stage(active, scope(), policy, manifest),
                Ok(Offer::AlreadyAccepted)
            );
        }
    }
    assert_eq!(fresh.accepted, []);
    assert_eq!(fresh.completed, [3145]);
    assert_eq!(active.accepted, [4873]);
    assert_eq!(active.completed, [3156]);
    assert!(!fresh.ready);
    assert!(!active.ready);
}

#[test]
fn original_errors_and_cap_precede_new_offer_stage_rules() {
    let empty = StageManifest::default();
    let fresh = snapshot(&[], &[3145]);
    for (input, expected, original) in [
        (snapshot(&[], &[]), scope(), QuestError::MissingPrevious),
        (snapshot(&[], &[3145, 3156]), scope(), QuestError::Hidden),
        (snapshot(&[], &[3145, 4873]), scope(), QuestError::Completed),
        (
            QuestSnapshot {
                ready: true,
                ..fresh
            },
            scope(),
            QuestError::InvalidSnapshot,
        ),
        (
            QuestSnapshot {
                selected: false,
                ..fresh
            },
            scope(),
            QuestError::IneligibleCharacter,
        ),
        (
            fresh,
            QuestScope {
                revision: 6,
                ..scope()
            },
            QuestError::WrongScope,
        ),
    ] {
        for stage in [ContentStage::Level86, ContentStage::Level100] {
            assert_eq!(
                offer_with_stage(input, expected, ProgressionPolicy::new(stage), &empty),
                Err(E::Original(original))
            );
        }
    }
    for phase in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
    ] {
        let policy = ProgressionPolicy::new(phase);
        for input in [fresh, snapshot(&[4873], &[3145])] {
            let incompatible = QuestSnapshot {
                level: 100,
                ..input
            };
            assert_eq!(
                offer_with_stage(incompatible, scope(), policy, &empty),
                Err(E::RoleBeyondStageCap)
            );
            assert_eq!(
                offer_with_stage(incompatible, scope(), ProgressionPolicy::default(), &empty),
                offer(incompatible, scope()).map_err(E::Original)
            );
        }
    }
}
