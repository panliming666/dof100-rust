//! Source-derived C21 parts over synthetic complete before/after observations.
//! Not captured full original packets or a real exchange commit.
use dof100_domain::{
    AccountId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_shared_materials::{
        SeriaCubeExchangeCandidate, SharedMaterialActorScope, SharedMaterialBalances,
        SharedMaterialKind as K, SharedMaterialRow, SharedMaterialScope, VerifiedSeriaCubeExchange,
        plan_seria_cube_exchange,
    },
    native_tutorial::ordinary_tutorial,
};
use dof100_server::{
    NativeCreation5WalletFacts,
    native_closed_starter_bag::ClosedStarterMainBagRole as Role,
    native_shared_seria_reply::{
        SharedSeriaReplyError as E, SharedSeriaReplySnapshot, prepare_shared_seria_reply_parts,
    },
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_wire::{GoldWallet14, InventoryNotification, InventoryRow153, Seria21Reply};
use std::num::NonZeroU64;

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn selection(role: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: role.identity().realm,
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}

fn current_fixture() -> (
    ValidatedNativePinnedJob9TutorialPayload,
    ValidatedNativePinnedJob9TutorialPayload,
    NativeCreation5WalletFacts,
) {
    let realm = NativeRealmKey::new(nz(1));
    let owner = AccountId::new(1).unwrap();
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    // Actual independently observed synthetic Cera wallet; not item1.
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm,
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner,
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 7000,
                    revision: 4,
                }),
            }],
        },
        VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let account = store
        .observe_pinned_account(realm, VERIFIED_NATIVE_NAME_PROFILE_ID, owner)
        .unwrap();
    let request = NativePinnedRosterRequest {
        realm,
        profile_id: VERIFIED_NATIVE_NAME_PROFILE_ID.into(),
        owner,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeEncodedRoleName::new(profile, b"SeriaSource9").unwrap(),
        job: 9,
        raw_branch: 0,
    };
    let proposal = store
        .plan_pinned_birth(owner, &request, 1766613600)
        .unwrap();
    let role = store
        .commit_pinned_birth(owner, &proposal, account.wallet())
        .unwrap()
        .role()
        .clone();
    let wallet = store
        .observe_pinned_account(realm, VERIFIED_NATIVE_NAME_PROFILE_ID, owner)
        .unwrap()
        .wallet()
        .unwrap();
    let wallet = NativeCreation5WalletFacts {
        realm: wallet.realm(),
        owner: wallet.owner(),
        profile,
        amount: wallet.amount(),
        revision: wallet.revision(),
    };
    let codec = NativePinnedJob9TutorialCodec::new(nz(1), VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let initial = codec
        .decode(&codec.encode_fresh(&role).unwrap(), role.identity(), 0)
        .unwrap();
    let scope = NativeJob9TutorialScope {
        realm,
        owner,
        character: role.identity().id,
        run: nz(7),
    };
    let mut p = codec
        .plan_event(&initial, selection(&initial), Event::Start(scope))
        .unwrap()
        .after()
        .clone();
    let mut bytes = Vec::new();
    for room in ordinary_tutorial(9).unwrap().rooms {
        let loaded = Event::Loaded(TrustedJob9TutorialLoad {
            scope,
            expected_revision: p.ledger().unwrap().revision(),
            map: room.map,
            x: room.x,
            y: room.y,
        });
        let next = codec.plan_event(&p, selection(&p), loaded).unwrap();
        p = next.after().clone();
        for &actor in room.enemies {
            let death = Event::Death(TrustedJob9TutorialDeath {
                scope,
                expected_revision: p.ledger().unwrap().revision(),
                map: room.map,
                actor,
            });
            let next = codec.plan_event(&p, selection(&p), death).unwrap();
            p = next.after().clone();
            bytes = next.after_bytes().to_vec();
        }
    }
    let terminal = codec.decode(&bytes, role.identity(), 24).unwrap();
    (initial, terminal, wallet)
}

fn pool(
    role: &ValidatedNativePinnedJob9TutorialPayload,
    rev: u64,
    target: K,
    color: u32,
    clear: u32,
) -> SharedMaterialBalances {
    SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            realm: role.identity().realm,
            owner: role.identity().owner,
            revision: rev,
        },
        &K::ALL.map(|kind| SharedMaterialRow {
            item: kind.item(),
            quantity: u64::from(if kind == target {
                color
            } else if kind == K::ColorlessCube {
                clear
            } else if kind == K::CommonSoul {
                1
            } else {
                0
            }),
        }),
    )
    .unwrap()
}

fn actor(
    role: &ValidatedNativePinnedJob9TutorialPayload,
    balances: &SharedMaterialBalances,
) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: balances.scope(),
        role: role.identity().id,
        role_revision: role.revision(),
        selection_generation: nz(3),
    }
}

fn snapshot<'a>(
    role: &'a ValidatedNativePinnedJob9TutorialPayload,
    balances: &'a SharedMaterialBalances,
    wallet: NativeCreation5WalletFacts,
) -> SharedSeriaReplySnapshot<'a> {
    let actor = actor(role, balances);
    SharedSeriaReplySnapshot {
        role: Role::Tutorial(role),
        actor,
        observed_actor: Some(actor),
        materials: balances,
        wallet: Some(wallet),
        fixed_plain_rows_verified: true,
    }
}

fn proposal(
    before: &SharedMaterialBalances,
    actor: SharedMaterialActorScope,
    target: K,
) -> SeriaCubeExchangeCandidate {
    plan_seria_cube_exchange(
        before,
        actor,
        VerifiedSeriaCubeExchange {
            scope: actor,
            target,
            quantity: 1,
            original_shop_validated: true,
            current_owner_role_verified: true,
            source_unlocked: true,
            target_unlocked: true,
        },
    )
    .unwrap()
}

fn body(item: u32, quantity: u32) -> [u8; 17] {
    let mut b = [0; 17];
    b[..4].copy_from_slice(&item.to_le_bytes());
    b[4..8].copy_from_slice(&quantity.to_le_bytes());
    b[8..12].copy_from_slice(&15u32.to_le_bytes());
    b[12..16].copy_from_slice(&2u32.to_le_bytes());
    b
}

fn row(slot: u16, item: u32, quantity: u32) -> InventoryRow153 {
    InventoryRow153 {
        slot,
        template: item,
        quantity,
        attributes: [0; 143],
    }
}

#[test]
fn source_derived_171_and_three_156_byte_parts_absolute_target_and_cleared_source() {
    let (_initial, role, wallet) = current_fixture();
    let before = pool(&role, 1, K::Cube3033, 4, 5);
    let after = pool(&role, 2, K::Cube3033, 5, 0);
    let proposal = proposal(&before, actor(&role, &before), K::Cube3033);
    let result = prepare_shared_seria_reply_parts(
        &proposal,
        &body(3033, 1),
        snapshot(&role, &before, wallet),
        snapshot(&role, &after, wallet),
    )
    .unwrap();
    let encoded = result.purchase().encode();
    assert_eq!(encoded.len(), 171);
    // Source layout, independently assembled constants, not full captured raw.
    let mut expected = [0u8; 171];
    expected[0] = 1;
    expected[13..17].copy_from_slice(&7000u32.to_le_bytes());
    expected[17..27].copy_from_slice(&[0x6b, 1, 0xd9, 0x0b, 0, 0, 5, 0, 0, 0]);
    assert_eq!(encoded, expected);
    assert_eq!(Seria21Reply::decode(&encoded).unwrap(), *result.purchase());
    let Seria21Reply::Accepted(accepted) = result.purchase() else {
        panic!("source success data");
    };
    assert_eq!(accepted.cera(), 7000);
    assert_eq!(accepted.gold(), 0);
    assert_eq!(accepted.reward().quantity, 5); // absolute total, not purchased1
    assert_eq!(
        result.material_deltas(),
        &[
            InventoryNotification::BagDelta(row(363, 3033, 5)),
            InventoryNotification::BagDelta(InventoryRow153::cleared(367)),
        ]
    );
    for (idx, delta) in result.material_deltas().iter().enumerate() {
        let encoded = delta.encode().unwrap();
        let prefix = if idx == 0 {
            [0, 1, 0, 0x6b, 1, 0xd9, 0x0b, 0, 0, 5, 0, 0, 0]
        } else {
            [0, 1, 0, 0x6f, 1, 255, 255, 255, 255, 0, 0, 0, 0]
        };
        assert_eq!(encoded.len(), 156);
        assert_eq!(&encoded[..13], &prefix);
        assert!(encoded[13..].iter().all(|&b| b == 0));
        assert_eq!(
            InventoryNotification::decode(delta.key(), &encoded).unwrap(),
            *delta
        );
    }
    let gold = result.gold().encode();
    let mut expected_gold = [0; 156];
    expected_gold[1] = 1;
    assert_eq!(gold, expected_gold);
    assert_eq!(GoldWallet14::decode(&gold).unwrap().total_gold(), 0);
    assert_eq!(result.actor(), actor(&role, &after));
}

#[test]
fn residual_source_and_other_colors_use_original_ascending_absolute_slots() {
    let (_, role, wallet) = current_fixture();
    for target in [K::Cube3033, K::Cube3034, K::Cube3035, K::Cube3036] {
        let before = pool(&role, 8, target, 7, 10);
        let after = pool(&role, 9, target, 8, 5);
        let candidate = proposal(&before, actor(&role, &before), target);
        let result = prepare_shared_seria_reply_parts(
            &candidate,
            &body(target.item(), 1),
            snapshot(&role, &before, wallet),
            snapshot(&role, &after, wallet),
        )
        .unwrap();
        assert_eq!(
            result.material_deltas(),
            &[
                InventoryNotification::BagDelta(row(target.slot(), target.item(), 8)),
                InventoryNotification::BagDelta(row(367, 3037, 5)),
            ]
        );
    }
}

#[test]
fn reject_wrong_observation_request_role_and_wallet_without_success_data() {
    let (initial, role, wallet) = current_fixture();
    let before = pool(&role, 1, K::Cube3033, 4, 5);
    let after = pool(&role, 2, K::Cube3033, 5, 0);
    let candidate = proposal(&before, actor(&role, &before), K::Cube3033);
    let b = snapshot(&role, &before, wallet);
    let a = snapshot(&role, &after, wallet);
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &body(3033, 2), b, a),
        Err(E::WrongRequest)
    );
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &body(3034, 1), b, a),
        Err(E::WrongRequest)
    );
    let mut wrong_body = body(3033, 1);
    wrong_body[12] = 3;
    assert!(prepare_shared_seria_reply_parts(&candidate, &wrong_body, b, a).is_err());
    let request = body(3033, 1);
    let mut wrong = a;
    wrong.role = Role::Unsupported;
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongCurrentRole)
    );
    wrong = a;
    wrong.role = Role::Tutorial(&initial);
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongCurrentRole)
    );
    wrong = a;
    wrong.actor.selection_generation = nz(99);
    wrong.observed_actor = Some(wrong.actor);
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongCurrentActor)
    );
    wrong = a;
    wrong.actor.account.owner = AccountId::new(2).unwrap();
    wrong.observed_actor = Some(wrong.actor);
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongCurrentActor)
    );
    wrong = a;
    wrong.observed_actor = None;
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongCurrentActor)
    );
    wrong = a;
    wrong.wallet = None;
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::UnknownOrChangedWallet)
    );
    wrong = a;
    wrong.wallet = Some(NativeCreation5WalletFacts {
        amount: 1,
        ..wallet
    });
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::UnknownOrChangedWallet)
    );
    wrong = a;
    wrong.wallet = Some(NativeCreation5WalletFacts {
        revision: 8,
        ..wallet
    });
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::UnknownOrChangedWallet)
    );
    let wrong_pool = pool(&role, 2, K::Cube3033, 6, 0);
    wrong = a;
    wrong.materials = &wrong_pool;
    assert_eq!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::WrongMaterialObservation)
    );
    wrong = a;
    wrong.fixed_plain_rows_verified = false;
    assert!(matches!(
        prepare_shared_seria_reply_parts(&candidate, &request, b, wrong),
        Err(E::ClosedBag(_))
    ));
}
