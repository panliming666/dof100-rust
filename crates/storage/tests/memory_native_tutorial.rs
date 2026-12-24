use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_tutorial::{TutorialError, TutorialReturn},
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, MemoryTutorialError as E,
    MemoryTutorialStart, NativeMemoryTutorialSession, SyntheticBirthAccount, SyntheticBirthRealm,
    SyntheticCeraSeed,
};
use std::{num::NonZeroU64, sync::Barrier, thread};

fn realm(k: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(k).unwrap())
}
fn owner(k: u64) -> AccountId {
    AccountId::new(k).unwrap()
}
fn repo(k: u64, world: u64) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(k),
        world_revision: world,
        next_id: 100,
        configured_max: 50,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 123,
                    revision: 8,
                }),
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 9,
                wallet: Some(SyntheticCeraSeed {
                    amount: 456,
                    revision: 10,
                }),
            },
        ],
    })
    .unwrap()
}
fn birth(store: &MemoryNativeBirthRepository, k: u64, raw: &[u8], job: u8) -> CharacterId {
    let before = store.observe_account(realm(k), owner(1)).unwrap();
    let req = NativeRosterRequest {
        realm: realm(k),
        owner: owner(1),
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeAsciiRoleName::new(raw).unwrap(),
        job,
        raw_branch: 0,
    };
    let candidate = store.plan_birth(owner(1), &req, 1766613600).unwrap();
    store
        .commit_birth(owner(1), &candidate, before.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn request(k: u64, id: CharacterId, run: u64, dungeon: u32) -> MemoryTutorialStart {
    MemoryTutorialStart {
        realm: realm(k),
        character: id,
        expected_role_revision: 0,
        run: NonZeroU64::new(run).unwrap(),
        dungeon,
    }
}
fn settle(session: &mut NativeMemoryTutorialSession<'_>) {
    let first = session.route().rooms[0];
    session
        .observe_loaded(session.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = session
        .route()
        .rooms
        .iter()
        .find(|r| r.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
}

#[test]
fn all_original_normal_tutorials_commit_actual_role_once_and_preserve_other_state() {
    use dof100_domain::native_tutorial::ordinary_tutorial;
    for job in 0..16 {
        let store = repo(1, 5);
        let id = birth(&store, 1, b"Fresh", job);
        let before = store.load_role(realm(1), owner(1), id).unwrap();
        let account = store.observe_account(realm(1), owner(1)).unwrap();
        let other = store.observe_account(realm(1), owner(2)).unwrap();
        assert!(!before.tutorial_finished());
        let r = request(1, id, 1, ordinary_tutorial(job).unwrap().dungeon);
        let mut session = store.start_tutorial(owner(1), r).unwrap();
        assert_eq!(
            store.commit_tutorial(realm(1), owner(1), &session).err(),
            Some(E::NotSettled)
        );
        assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), before);
        settle(&mut session);
        assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), before);
        let receipt = store.commit_tutorial(realm(1), owner(1), &session).unwrap();
        let after = store.load_role(realm(1), owner(1), id).unwrap();
        assert_eq!(&after, receipt.role());
        assert!(after.tutorial_finished());
        assert_eq!(after.revision(), before.revision() + 1);
        assert_eq!(after.identity(), before.identity());
        assert_eq!(after.birth_profile(), before.birth_profile());
        assert_eq!(after.items(), before.items());
        assert_eq!(after.native_quests(), before.native_quests());
        assert!(!after.birth_profile().tutorial_finished());
        assert_eq!(
            after.birth_profile().fatigue_remaining(),
            before.birth_profile().fatigue_remaining()
        );
        let current = store.observe_account(realm(1), owner(1)).unwrap();
        assert_eq!(current.world_revision(), account.world_revision() + 1);
        assert_eq!(current.world_revision(), receipt.world_revision());
        assert_eq!(current.wallet(), account.wallet());
        assert_eq!(current.roster_revision(), account.roster_revision());
        assert_eq!(current.roster(), account.roster());
        let current_other = store.observe_account(realm(1), owner(2)).unwrap();
        assert_eq!(current_other.wallet(), other.wallet());
        assert_eq!(current_other.roster_revision(), other.roster_revision());
        assert_eq!(current_other.roster(), other.roster());
        assert_eq!(
            store
                .start_tutorial(
                    owner(1),
                    MemoryTutorialStart {
                        expected_role_revision: after.revision(),
                        ..r
                    }
                )
                .err(),
            Some(E::AlreadyFinished)
        );
        assert_eq!(store.start_tutorial(owner(1), r).err(), Some(E::StaleRole));
        assert_eq!(
            store.commit_tutorial(realm(1), owner(1), &session).err(),
            Some(E::StaleRole)
        );
        assert_eq!(
            session.plan_memory_return(&receipt).unwrap(),
            TutorialReturn {
                town: 38,
                area: 0,
                x: 1677,
                y: 222,
                direction: 5
            }
        );
        assert_eq!(session.plan_memory_return(&receipt), Err(E::WrongReceipt));
        assert_eq!(birth(&store, 1, b"Next", job).get(), id.get() + 1);
    }
}

#[test]
fn cross_realm_owner_repository_and_unissued_duplicate_session_cannot_commit_or_return() {
    let store = repo(1, 5);
    let other_store = repo(1, 5);
    let id = birth(&store, 1, b"Same", 0);
    let other_id = birth(&other_store, 1, b"Same", 0);
    let r = request(1, id, 1, 7115);
    assert_eq!(
        store.start_tutorial(owner(2), r).err(),
        Some(E::Store(MemoryNativeBirthError::RoleNotFound))
    );
    assert_eq!(
        store
            .start_tutorial(
                owner(1),
                MemoryTutorialStart {
                    realm: realm(9),
                    ..r
                }
            )
            .err(),
        Some(E::Store(MemoryNativeBirthError::WrongRealm))
    );
    let before = store.load_role(realm(1), owner(1), id).unwrap();
    let mut a = store.start_tutorial(owner(1), r).unwrap();
    let mut duplicate = store.start_tutorial(owner(1), r).unwrap();
    let mut b = other_store
        .start_tutorial(owner(1), request(1, other_id, 1, 7115))
        .unwrap();
    settle(&mut a);
    settle(&mut duplicate);
    settle(&mut b);
    assert_eq!(
        store.commit_tutorial(realm(1), owner(2), &a).err(),
        Some(E::WrongRole)
    );
    assert_eq!(
        store.commit_tutorial(realm(9), owner(1), &a).err(),
        Some(E::WrongRole)
    );
    assert_eq!(
        store.commit_tutorial(realm(1), owner(1), &b).err(),
        Some(E::WrongRepository)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), before);
    let proof = store.commit_tutorial(realm(1), owner(1), &a).unwrap();
    assert_eq!(b.plan_memory_return(&proof), Err(E::WrongReceipt));
    assert_eq!(duplicate.plan_memory_return(&proof), Err(E::WrongReceipt));
    assert_eq!(
        store.commit_tutorial(realm(1), owner(1), &duplicate).err(),
        Some(E::StaleRole)
    );
    a.plan_memory_return(&proof).unwrap();
}

#[test]
fn actual_writer_lock_allows_only_one_of_two_fully_settled_runs() {
    let store = repo(1, 5);
    let id = birth(&store, 1, b"Fresh", 7);
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let mut a = store
        .start_tutorial(owner(1), request(1, id, 1, 7112))
        .unwrap();
    let mut b = store
        .start_tutorial(owner(1), request(1, id, 2, 7112))
        .unwrap();
    settle(&mut a);
    settle(&mut b);
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        let one = s.spawn(|| {
            barrier.wait();
            store.commit_tutorial(realm(1), owner(1), &a).map(|_| ())
        });
        let two = s.spawn(|| {
            barrier.wait();
            store.commit_tutorial(realm(1), owner(1), &b).map(|_| ())
        });
        let results = [one.join().unwrap(), two.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results.iter().filter(|r| **r == Err(E::StaleRole)).count(),
            1
        );
    });
    assert_eq!(
        store
            .observe_account(realm(1), owner(1))
            .unwrap()
            .world_revision(),
        before.world_revision() + 1
    );
    assert_eq!(
        store.load_role(realm(1), owner(1), id).unwrap().revision(),
        1
    );
}

#[test]
fn invalid_observations_and_world_overflow_leave_real_native_role_pending() {
    let store = repo(1, u64::MAX - 1);
    let id = birth(&store, 1, b"Fresh", 0);
    let before = store.load_role(realm(1), owner(1), id).unwrap();
    let account = store.observe_account(realm(1), owner(1)).unwrap();
    let mut s = store
        .start_tutorial(owner(1), request(1, id, 1, 7115))
        .unwrap();
    assert_eq!(
        s.observe_settlement(s.scope(), 53130, &[416, 417, 418, 419, 420]),
        Err(E::Domain(TutorialError::WrongRoom))
    );
    settle(&mut s);
    assert_eq!(
        store.commit_tutorial(realm(1), owner(1), &s).err(),
        Some(E::Overflow)
    );
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), before);
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), account);
    // Memory is deliberately volatile: a freshly provisioned new realm has no
    // previous role or completed flag, not an automatic restart restore.
    let fresh = repo(2, 0);
    assert_eq!(
        fresh.load_role(realm(2), owner(1), id).err(),
        Some(MemoryNativeBirthError::RoleNotFound)
    );
}
