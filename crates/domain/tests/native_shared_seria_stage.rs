use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, SERIA_SHOP,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialError, SharedMaterialKind,
        SharedMaterialRow, SharedMaterialScope, VerifiedSeriaCubeExchange,
        plan_seria_cube_exchange,
    },
    native_shared_seria_stage::{SharedSeriaStageError, plan_seria_cube_exchange_with_stage},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
};
use std::num::NonZeroU64;

type E = SharedSeriaStageError;
type K = SharedMaterialKind;

fn fixture() -> (SharedMaterialBalances, SharedMaterialActorScope) {
    let scope = SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(2).unwrap(),
        revision: 7,
    };
    let rows = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: if kind == K::ColorlessCube { 25 } else { 1 },
    });
    let balance = SharedMaterialBalances::restore_complete(scope, &rows).unwrap();
    let actor = SharedMaterialActorScope {
        account: scope,
        role: CharacterId::new(3).unwrap(),
        role_revision: 8,
        selection_generation: NonZeroU64::MIN,
    };
    (balance, actor)
}

fn proof(scope: SharedMaterialActorScope, target: K) -> VerifiedSeriaCubeExchange {
    VerifiedSeriaCubeExchange {
        scope,
        target,
        quantity: 1,
        original_shop_validated: true,
        current_owner_role_verified: true,
        source_unlocked: true,
        target_unlocked: true,
    }
}

#[test]
fn each_original_color_is_unchanged_in_default_and_unknown_denied_earlier() {
    let (balance, actor) = fixture();
    let original_balance = balance.clone();
    let empty = StageManifest::default();
    for target in [K::Cube3033, K::Cube3034, K::Cube3035, K::Cube3036] {
        let proof = proof(actor, target);
        let original = plan_seria_cube_exchange(&balance, actor, proof).unwrap();
        assert_eq!(
            plan_seria_cube_exchange_with_stage(
                &balance,
                actor,
                proof,
                ProgressionPolicy::default(),
                &empty,
            )
            .unwrap(),
            original
        );
        for stage in [
            ContentStage::Level86,
            ContentStage::Level90,
            ContentStage::Level95,
        ] {
            assert_eq!(
                plan_seria_cube_exchange_with_stage(
                    &balance,
                    actor,
                    proof,
                    ProgressionPolicy::new(stage),
                    &empty,
                ),
                Err(E::StageDenied(ContentAdmission::UnknownRequirement))
            );
        }
    }
    assert_eq!(balance, original_balance);
}

#[test]
fn explicit_synthetic_operator_rule_is_per_offer_not_historical_release() {
    let (balance, actor) = fixture();
    let one = proof(actor, K::Cube3033);
    let other = proof(actor, K::Cube3034);
    let manifest = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::ShopOffer {
            shop: SERIA_SHOP,
            item: K::Cube3033.item(),
        },
        required_stage: ContentStage::Level90,
    }])
    .unwrap();
    let original = plan_seria_cube_exchange(&balance, actor, one).unwrap();
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
        ContentStage::Level100,
    ] {
        let policy = ProgressionPolicy::new(stage);
        let chosen = plan_seria_cube_exchange_with_stage(&balance, actor, one, policy, &manifest);
        if stage == ContentStage::Level86 {
            assert_eq!(chosen, Err(E::StageDenied(ContentAdmission::StageLocked)));
        } else {
            assert_eq!(chosen.unwrap(), original);
        }
        let unmatched =
            plan_seria_cube_exchange_with_stage(&balance, actor, other, policy, &manifest);
        if stage == ContentStage::Level100 {
            assert_eq!(
                unmatched.unwrap(),
                plan_seria_cube_exchange(&balance, actor, other).unwrap()
            );
        } else {
            assert_eq!(
                unmatched,
                Err(E::StageDenied(ContentAdmission::UnknownRequirement))
            );
        }
    }
    assert_eq!(balance.quantity(K::ColorlessCube), 25);
    assert_eq!(balance.scope().revision, 7);
}

#[test]
fn unchanged_source_errors_precede_stage_rules() {
    let (balance, actor) = fixture();
    let valid = proof(actor, K::Cube3033);
    let manifest = StageManifest::default();
    let wrong = SharedMaterialActorScope {
        role_revision: 9,
        ..actor
    };
    for (bad, error) in [
        (
            VerifiedSeriaCubeExchange {
                scope: wrong,
                ..valid
            },
            SharedMaterialError::StaleObservation,
        ),
        (
            VerifiedSeriaCubeExchange {
                original_shop_validated: false,
                ..valid
            },
            SharedMaterialError::UnverifiedOperation,
        ),
        (
            VerifiedSeriaCubeExchange {
                source_unlocked: false,
                ..valid
            },
            SharedMaterialError::Locked,
        ),
        (
            proof(actor, K::GoldCube),
            SharedMaterialError::UnsupportedExchange,
        ),
        (
            VerifiedSeriaCubeExchange {
                quantity: 0,
                ..valid
            },
            SharedMaterialError::InvalidQuantity,
        ),
        (
            VerifiedSeriaCubeExchange {
                quantity: 6,
                ..valid
            },
            SharedMaterialError::InsufficientMaterial,
        ),
    ] {
        assert_eq!(plan_seria_cube_exchange(&balance, actor, bad), Err(error));
        for stage in [ContentStage::Level86, ContentStage::Level100] {
            assert_eq!(
                plan_seria_cube_exchange_with_stage(
                    &balance,
                    actor,
                    bad,
                    ProgressionPolicy::new(stage),
                    &manifest,
                ),
                Err(E::Original(error))
            );
        }
    }
    assert_eq!(balance.quantity(K::ColorlessCube), 25);
}
