use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_collection::*,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
};
use std::num::NonZeroU64;

type K = SharedMaterialKind;
type C = SharedCollectionCost;

fn account() -> SharedMaterialScope {
    SharedMaterialScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision: 3,
    }
}

fn balances(rows: &[(K, u32)]) -> SharedMaterialBalances {
    let complete = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: rows
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, n)| u64::from(*n)),
    });
    SharedMaterialBalances::restore_complete(account(), &complete).unwrap()
}

fn actor(id: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: account(),
        role: CharacterId::new(id).unwrap(),
        role_revision: 10,
        selection_generation: NonZeroU64::new(11).unwrap(),
    }
}

fn proof<'a>(
    actor: SharedMaterialActorScope,
    level: u8,
    active: &'a [u16],
    done: &'a [u16],
    gold: u32,
) -> SharedCollectionObservation<'a> {
    SharedCollectionObservation {
        actor,
        current_owner_and_original_eligible: true,
        level,
        accepted: active,
        effective_completed: done,
        role_gold: gold,
        lock_evidence_complete: true,
        locked: &[],
    }
}

fn mat(kind: K, count: u32) -> C {
    C::AccountMaterial { kind, count }
}

#[test]
fn each_exact_supported_quest_preserves_cost_order_from_source() {
    let pool = balances(&[
        (K::Cube3033, 1000),
        (K::Cube3034, 1000),
        (K::Cube3035, 1000),
        (K::Cube3036, 1000),
        (K::ColorlessCube, 300),
        (K::GoldCube, 12345),
        (K::EpicSoul, 98765),
    ]);
    let a = actor(4);
    let cases: &[(u16, u8, u16, &[C])] = &[
        (
            649,
            60,
            674,
            &[
                C::RoleGold(150000),
                mat(K::Cube3033, 1000),
                mat(K::Cube3036, 1000),
            ],
        ),
        (
            650,
            65,
            675,
            &[
                C::RoleGold(400000),
                mat(K::Cube3034, 1000),
                mat(K::Cube3035, 1000),
            ],
        ),
        (676, 60, 649, &[mat(K::ColorlessCube, 100)]),
        (677, 65, 650, &[mat(K::ColorlessCube, 200)]),
        (2711, 90, 2636, &[mat(K::ColorlessCube, 300)]),
        (3209, 29, 3208, &[mat(K::ColorlessCube, 100)]),
        (3270, 38, 3269, &[mat(K::ColorlessCube, 20)]),
    ];
    assert_eq!(
        QUESTS,
        cases.iter().map(|row| row.0).collect::<Vec<_>>().as_slice()
    );
    let before = pool.clone();
    for &(quest, level, previous, cost) in cases {
        // Closed metadata arithmetic test only; not a created high-level role.
        let active = [quest];
        let done = [previous];
        let result = inspect(&pool, a, proof(a, level, &active, &done, 400000), quest).unwrap();
        assert_eq!(result.missing_mask, 0);
        assert_eq!(result.cost_preview.as_deref(), Some(cost));
        assert_eq!(result.actor, a);
    }
    assert_eq!(pool, before);
}

#[test]
fn one_account_pool_and_independent_role_gold_no_mirror_sum() {
    let pool = balances(&[(K::Cube3033, 999), (K::Cube3036, 1000)]);
    let a = actor(4);
    let b = actor(5);
    let first = inspect(&pool, a, proof(a, 60, &[649], &[674], 150000), 649).unwrap();
    let second = inspect(&pool, b, proof(b, 60, &[649], &[674], 149999), 649).unwrap();
    assert_eq!(first.missing_mask, 2);
    assert_eq!(second.missing_mask, 3);
    assert_eq!(first.cost_preview, None);
    assert_eq!(second.cost_preview, None);
    assert_eq!(pool.quantity(K::Cube3033), 999);
    assert_eq!(pool.scope().revision, 3);
}

#[test]
fn locks_and_shortage_follow_original_pair_mask() {
    let pool = balances(&[(K::Cube3033, 1000), (K::Cube3036, 1000)]);
    let a = actor(4);
    let p = proof(a, 60, &[649], &[674], 150000);
    let locked = SharedCollectionObservation {
        locked: &[K::Cube3036],
        ..p
    };
    assert_eq!(inspect(&pool, a, locked, 649).unwrap().missing_mask, 4);
    assert_eq!(inspect(&pool, a, locked, 649).unwrap().cost_preview, None);
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                lock_evidence_complete: false,
                ..p
            },
            649
        ),
        Err(SharedCollectionError::UnknownLocks)
    );
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                locked: &[K::Cube3033, K::Cube3033],
                ..p
            },
            649
        ),
        Err(SharedCollectionError::UnknownLocks)
    );
    assert_eq!(pool.quantity(K::Cube3036), 1000);
}

#[test]
fn source_gates_and_identity_are_not_bypassed_by_pool_quantity() {
    let pool = balances(&[(K::ColorlessCube, 300)]);
    let a = actor(4);
    let p = proof(a, 60, &[676], &[649], 0);
    assert_eq!(inspect(&pool, a, p, 676).unwrap().missing_mask, 0);
    for bad in [
        SharedCollectionObservation { level: 59, ..p },
        SharedCollectionObservation { accepted: &[], ..p },
        SharedCollectionObservation {
            effective_completed: &[],
            ..p
        },
        SharedCollectionObservation {
            effective_completed: &[649, 676],
            ..p
        },
        SharedCollectionObservation {
            current_owner_and_original_eligible: false,
            ..p
        },
    ] {
        assert_eq!(
            inspect(&pool, a, bad, 676),
            Err(SharedCollectionError::Ineligible)
        );
    }
    let mut foreign = a;
    foreign.account.owner = AccountId::new(8).unwrap();
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                actor: foreign,
                ..p
            },
            676
        ),
        Err(SharedCollectionError::WrongAccount)
    );
    foreign = a;
    foreign.account.revision += 1;
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                actor: foreign,
                ..p
            },
            676
        ),
        Err(SharedCollectionError::StaleObservation)
    );
    foreign = a;
    foreign.role_revision += 1;
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                actor: foreign,
                ..p
            },
            676
        ),
        Err(SharedCollectionError::StaleObservation)
    );
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                actor: actor(5),
                ..p
            },
            676
        ),
        Err(SharedCollectionError::StaleObservation)
    );
    for unknown in [12829, 3622, 3763, 2636, 3182] {
        assert_eq!(
            inspect(&pool, a, p, unknown),
            Err(SharedCollectionError::UnsupportedQuest)
        );
    }
    assert_eq!(
        inspect(
            &pool,
            a,
            SharedCollectionObservation {
                role_gold: u32::MAX,
                ..p
            },
            676
        ),
        Err(SharedCollectionError::Overflow)
    );
}
