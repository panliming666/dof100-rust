use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
};
use dof100_storage::memory_native_birth::{
    FreshRoleDeletionRequest, MemoryFreshDeletionError as E, MemoryNativeBirthError,
    MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::{num::NonZeroU64, sync::Barrier, thread};

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn genesis(world: u64, roster: u64) -> SyntheticBirthRealm {
    SyntheticBirthRealm {
        realm: realm(1),
        world_revision: world,
        next_id: 100,
        configured_max: 50,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: roster,
                wallet: Some(SyntheticCeraSeed {
                    amount: 123,
                    revision: 4,
                }),
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 456,
                    revision: 8,
                }),
            },
        ],
    }
}
fn repo(world: u64, roster: u64) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_synthetic(genesis(world, roster)).unwrap()
}
fn birth(store: &MemoryNativeBirthRepository, who: AccountId, raw: &[u8]) -> CharacterId {
    let account = store.observe_account(realm(1), who).unwrap();
    let r = NativeRosterRequest {
        realm: realm(1),
        owner: who,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeAsciiRoleName::new(raw).unwrap(),
        job: 0,
        raw_branch: 0,
    };
    let c = store.plan_birth(who, &r, 1766613600).unwrap();
    store
        .commit_birth(who, &c, account.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn request(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    raw: &[u8],
) -> FreshRoleDeletionRequest {
    let a = store.observe_account(realm(1), owner(1)).unwrap();
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    FreshRoleDeletionRequest {
        realm: realm(1),
        character: id,
        exact_name: NativeAsciiRoleName::new(raw).unwrap(),
        expected_world_revision: a.world_revision(),
        expected_roster_revision: a.roster_revision(),
        expected_role_revision: row.revision(),
    }
}

#[test]
fn actual_removal_reuses_name_and_empty_slot_but_never_character_id() {
    let store = repo(8, 10);
    let id = birth(&store, owner(1), b"Alpha");
    let second = birth(&store, owner(1), b"Second");
    let other = birth(&store, owner(2), b"Other");
    let row = store.load_role(realm(1), owner(1), id).unwrap();
    let keep = store.load_role(realm(1), owner(1), second).unwrap();
    let other_row = store.load_role(realm(1), owner(2), other).unwrap();
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let other_before = store.observe_account(realm(1), owner(2)).unwrap();
    let r = request(&store, id, b"Alpha");
    let selected = store.select_fresh_deletion(owner(1), &r).unwrap();
    assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
    let result = store
        .commit_fresh_deletion(realm(1), owner(1), &selected)
        .unwrap();
    assert_eq!(result.deleted(), row.identity());
    assert_eq!(result.next_id(), 103);
    assert_eq!(
        result.account().world_revision(),
        before.world_revision() + 1
    );
    assert_eq!(
        result.account().roster_revision(),
        before.roster_revision() + 1
    );
    assert_eq!(result.account().wallet(), before.wallet());
    assert_eq!(result.account().roster(), &[keep.identity().clone()]);
    assert_eq!(
        &store.observe_account(realm(1), owner(1)).unwrap(),
        result.account()
    );
    assert_eq!(
        store.load_role(realm(1), owner(1), id),
        Err(MemoryNativeBirthError::RoleNotFound)
    );
    assert_eq!(store.load_role(realm(1), owner(1), second).unwrap(), keep);
    assert_eq!(
        store.load_role(realm(1), owner(2), other).unwrap(),
        other_row
    );
    let other_after = store.observe_account(realm(1), owner(2)).unwrap();
    assert_eq!(other_after.wallet(), other_before.wallet());
    assert_eq!(
        other_after.roster_revision(),
        other_before.roster_revision()
    );
    assert_eq!(other_after.roster(), other_before.roster());
    assert_eq!(
        store.commit_fresh_deletion(realm(1), owner(1), &selected),
        Err(E::Store(MemoryNativeBirthError::RoleNotFound))
    );
    let reused = birth(&store, owner(1), b"Alpha");
    assert_eq!(reused.get(), 103);
    assert_ne!(reused, id);
    assert_eq!(
        store
            .load_role(realm(1), owner(1), reused)
            .unwrap()
            .identity()
            .slot,
        0
    );
}

#[test]
fn ordinal_name_real_owner_realm_repository_and_versions_fail_without_writing() {
    let store = repo(8, 10);
    let duplicate = repo(8, 10);
    let id = birth(&store, owner(1), b"Alpha");
    let other_id = birth(&duplicate, owner(1), b"Alpha");
    let actual = request(&store, id, b"Alpha");
    let other = duplicate
        .select_fresh_deletion(owner(1), &request(&duplicate, other_id, b"Alpha"))
        .unwrap();
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        store
            .select_fresh_deletion(owner(1), &request(&store, id, b"ALPHA"))
            .err(),
        Some(E::WrongName)
    );
    assert_eq!(
        store.select_fresh_deletion(owner(2), &actual).err(),
        Some(E::Store(MemoryNativeBirthError::RoleNotFound))
    );
    assert_eq!(
        store
            .select_fresh_deletion(
                owner(1),
                &FreshRoleDeletionRequest {
                    realm: realm(2),
                    ..actual.clone()
                }
            )
            .err(),
        Some(E::Store(MemoryNativeBirthError::WrongRealm))
    );
    let mut stale = actual.clone();
    stale.expected_world_revision -= 1;
    assert_eq!(
        store.select_fresh_deletion(owner(1), &stale).err(),
        Some(E::Stale)
    );
    stale = actual.clone();
    stale.expected_roster_revision -= 1;
    assert_eq!(
        store.select_fresh_deletion(owner(1), &stale).err(),
        Some(E::Stale)
    );
    let selected = store.select_fresh_deletion(owner(1), &actual).unwrap();
    assert_eq!(
        store.commit_fresh_deletion(realm(1), owner(1), &other),
        Err(E::WrongRepository)
    );
    assert_eq!(
        store.commit_fresh_deletion(realm(2), owner(1), &selected),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_fresh_deletion(realm(1), owner(2), &selected),
        Err(E::WrongRole)
    );
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
    birth(&store, owner(2), b"Other");
    let changed = store.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        store.commit_fresh_deletion(realm(1), owner(1), &selected),
        Err(E::Stale)
    );
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), changed);
}

#[test]
fn any_committed_equipment_change_excludes_a_role_from_fresh_deletion() {
    let store = repo(8, 10);
    let id = birth(&store, owner(1), b"Alpha");
    let selected = store
        .select_fresh_deletion(owner(1), &request(&store, id, b"Alpha"))
        .unwrap();
    let worn = store
        .select_starter_role(realm(1), owner(1), id, 0)
        .unwrap();
    let asset = worn.role().live_starter();
    let item = asset.instances()[0];
    store
        .commit_starter_move(
            realm(1),
            owner(1),
            &worn,
            StarterMoveRequest {
                scope: asset.scope(),
                local_id: item.local_id,
                item: item.item,
                source: item.position,
                target: StarterMoveTarget::AutoBag,
            },
        )
        .unwrap();
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        store.commit_fresh_deletion(realm(1), owner(1), &selected),
        Err(E::Stale)
    );
    assert_eq!(
        store
            .select_fresh_deletion(owner(1), &request(&store, id, b"Alpha"))
            .err(),
        Some(E::NotFresh)
    );
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
    assert_eq!(
        store.load_role(realm(1), owner(1), id).unwrap().revision(),
        1
    );
}

#[test]
fn same_selection_concurrency_and_both_revision_overflows_are_atomic() {
    let store = repo(8, 10);
    let id = birth(&store, owner(1), b"Alpha");
    let selected = store
        .select_fresh_deletion(owner(1), &request(&store, id, b"Alpha"))
        .unwrap();
    let a = store.observe_account(realm(1), owner(1)).unwrap();
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        let one = s.spawn(|| {
            barrier.wait();
            store.commit_fresh_deletion(realm(1), owner(1), &selected)
        });
        let two = s.spawn(|| {
            barrier.wait();
            store.commit_fresh_deletion(realm(1), owner(1), &selected)
        });
        let results = [one.join().unwrap(), two.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(
                    |r| r.as_ref().err() == Some(&E::Store(MemoryNativeBirthError::RoleNotFound))
                )
                .count(),
            1
        );
    });
    assert_eq!(
        store
            .observe_account(realm(1), owner(1))
            .unwrap()
            .world_revision(),
        a.world_revision() + 1
    );
    for (world, roster) in [(u64::MAX - 1, 10), (8, u64::MAX - 1)] {
        let store = repo(world, roster);
        let id = birth(&store, owner(1), b"Alpha");
        let row = store.load_role(realm(1), owner(1), id).unwrap();
        let a = store.observe_account(realm(1), owner(1)).unwrap();
        let selected = store
            .select_fresh_deletion(owner(1), &request(&store, id, b"Alpha"))
            .unwrap();
        assert_eq!(
            store.commit_fresh_deletion(realm(1), owner(1), &selected),
            Err(E::Overflow)
        );
        assert_eq!(store.load_role(realm(1), owner(1), id).unwrap(), row);
        assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), a);
    }
}

#[test]
fn pinned_realm_is_not_an_ascii_deletion_authority() {
    let pinned = MemoryNativeBirthRepository::new_pinned_synthetic(
        genesis(8, 10),
        VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let ascii = repo(8, 10);
    let id = birth(&ascii, owner(1), b"Alpha");
    let r = request(&ascii, id, b"Alpha");
    let before = pinned
        .observe_pinned_account(realm(1), VERIFIED_NATIVE_NAME_PROFILE_ID, owner(1))
        .unwrap();
    assert_eq!(
        pinned.select_fresh_deletion(owner(1), &r).err(),
        Some(E::Store(MemoryNativeBirthError::WrongNameMode))
    );
    let selected = ascii.select_fresh_deletion(owner(1), &r).unwrap();
    assert_eq!(
        pinned.commit_fresh_deletion(realm(1), owner(1), &selected),
        Err(E::WrongRepository)
    );
    assert_eq!(
        pinned
            .observe_pinned_account(realm(1), VERIFIED_NATIVE_NAME_PROFILE_ID, owner(1))
            .unwrap(),
        before
    );
}
