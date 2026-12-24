use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterRequest,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
};
use dof100_storage::memory_native_birth::{
    FreshRoleDeletionRequest, MemoryFreshDeletionError as E, MemoryNativeBirthError,
    MemoryNativeBirthRepository, MemoryPinnedTutorialStart, PinnedFreshRoleDeletionRequest,
    SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::{num::NonZeroU64, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}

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
    MemoryNativeBirthRepository::new_pinned_synthetic(genesis(world, roster), PROFILE).unwrap()
}
fn birth(store: &MemoryNativeBirthRepository, who: AccountId, raw: &[u8]) -> CharacterId {
    let account = store
        .observe_pinned_account(realm(1), PROFILE, who)
        .unwrap();
    let r = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: who,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: name(raw),
        job: 0,
        raw_branch: 0,
    };
    let c = store.plan_pinned_birth(who, &r, 1766613600).unwrap();
    store
        .commit_pinned_birth(who, &c, account.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn request(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    raw: &[u8],
) -> PinnedFreshRoleDeletionRequest {
    let a = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let row = store
        .load_pinned_role(realm(1), PROFILE, owner(1), id)
        .unwrap();
    PinnedFreshRoleDeletionRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        character: id,
        exact_name: name(raw),
        expected_world_revision: a.world_revision(),
        expected_roster_revision: a.roster_revision(),
        expected_role_revision: row.revision(),
    }
}

#[test]
fn actual_removal_reuses_name_and_empty_slot_but_never_character_id() {
    for raw in [CJK, NON_BMP] {
        let store = repo(8, 10);
        let id = birth(&store, owner(1), raw);
        let second = birth(&store, owner(1), b"Second");
        let other = birth(&store, owner(2), b"Other");
        let row = store
            .load_pinned_role(realm(1), PROFILE, owner(1), id)
            .unwrap();
        let keep = store
            .load_pinned_role(realm(1), PROFILE, owner(1), second)
            .unwrap();
        let other_row = store
            .load_pinned_role(realm(1), PROFILE, owner(2), other)
            .unwrap();
        let before = store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap();
        let other_before = store
            .observe_pinned_account(realm(1), PROFILE, owner(2))
            .unwrap();
        let r = request(&store, id, raw);
        let selected = store.select_pinned_fresh_deletion(owner(1), &r).unwrap();
        assert_eq!(
            store
                .load_pinned_role(realm(1), PROFILE, owner(1), id)
                .unwrap(),
            row
        );
        let result = store
            .commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected)
            .unwrap();
        assert_eq!(result.deleted(), row.identity());
        assert_eq!(result.deleted().name.raw(), raw);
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
            &store
                .observe_pinned_account(realm(1), PROFILE, owner(1))
                .unwrap(),
            result.account()
        );
        assert_eq!(
            store.load_pinned_role(realm(1), PROFILE, owner(1), id),
            Err(MemoryNativeBirthError::RoleNotFound)
        );
        assert_eq!(
            store
                .load_pinned_role(realm(1), PROFILE, owner(1), second)
                .unwrap(),
            keep
        );
        assert_eq!(
            store
                .load_pinned_role(realm(1), PROFILE, owner(2), other)
                .unwrap(),
            other_row
        );
        let other_after = store
            .observe_pinned_account(realm(1), PROFILE, owner(2))
            .unwrap();
        assert_eq!(other_after.wallet(), other_before.wallet());
        assert_eq!(
            other_after.roster_revision(),
            other_before.roster_revision()
        );
        assert_eq!(other_after.roster(), other_before.roster());
        assert_eq!(
            store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
            Err(E::Store(MemoryNativeBirthError::RoleNotFound))
        );
        let reused = birth(&store, owner(1), raw);
        assert_eq!(reused.get(), 103);
        assert_ne!(reused, id);
        assert_eq!(
            store
                .load_pinned_role(realm(1), PROFILE, owner(1), reused)
                .unwrap()
                .identity()
                .slot,
            0
        );
    }
}

#[test]
fn ordinal_name_real_owner_realm_repository_and_versions_fail_without_writing() {
    let store = repo(8, 10);
    let duplicate = repo(8, 10);
    let id = birth(&store, owner(1), &[0xa3, 0xc1]);
    let other_id = birth(&duplicate, owner(1), &[0xa3, 0xc1]);
    let actual = request(&store, id, &[0xa3, 0xc1]);
    let other = duplicate
        .select_pinned_fresh_deletion(owner(1), &request(&duplicate, other_id, &[0xa3, 0xc1]))
        .unwrap();
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    assert!(name(&[0xa3, 0xc1]).ordinal_ignore_case_eq(&name(&[0xa3, 0xe1])));
    assert_eq!(
        store
            .select_pinned_fresh_deletion(owner(1), &request(&store, id, &[0xa3, 0xe1]))
            .err(),
        Some(E::WrongName)
    );
    assert_eq!(
        store.select_pinned_fresh_deletion(owner(2), &actual).err(),
        Some(E::Store(MemoryNativeBirthError::RoleNotFound))
    );
    assert_eq!(
        store
            .select_pinned_fresh_deletion(
                owner(1),
                &PinnedFreshRoleDeletionRequest {
                    realm: realm(2),
                    ..actual.clone()
                }
            )
            .err(),
        Some(E::Store(MemoryNativeBirthError::WrongRealm))
    );
    let mut wrong_profile = actual.clone();
    wrong_profile.profile_id = "windows-nls".to_owned();
    assert_eq!(
        store
            .select_pinned_fresh_deletion(owner(1), &wrong_profile)
            .err(),
        Some(E::Store(MemoryNativeBirthError::PinnedProfile(
            NativeEncodedNameError::UnsupportedProfile
        )))
    );
    assert_eq!(
        NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            &[0x81]
        ),
        Err(NativeEncodedNameError::NonCanonicalEncoding)
    );
    let mut stale = actual.clone();
    stale.expected_world_revision -= 1;
    assert_eq!(
        store.select_pinned_fresh_deletion(owner(1), &stale).err(),
        Some(E::Stale)
    );
    stale = actual.clone();
    stale.expected_roster_revision -= 1;
    assert_eq!(
        store.select_pinned_fresh_deletion(owner(1), &stale).err(),
        Some(E::Stale)
    );
    stale = actual.clone();
    stale.expected_role_revision += 1;
    assert_eq!(
        store.select_pinned_fresh_deletion(owner(1), &stale).err(),
        Some(E::Stale)
    );
    let selected = store
        .select_pinned_fresh_deletion(owner(1), &actual)
        .unwrap();
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(1), "unknown", owner(1), &selected),
        Err(E::Store(MemoryNativeBirthError::PinnedProfile(
            NativeEncodedNameError::UnsupportedProfile
        )))
    );
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &other),
        Err(E::WrongRepository)
    );
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(2), PROFILE, owner(1), &selected),
        Err(E::WrongRole)
    );
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(2), &selected),
        Err(E::WrongRole)
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    birth(&store, owner(2), b"Other");
    let changed = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
        Err(E::Stale)
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        changed
    );
}

#[test]
fn any_committed_equipment_change_excludes_a_role_from_fresh_deletion() {
    let store = repo(8, 10);
    let id = birth(&store, owner(1), &[0xa3, 0xc1]);
    let selected = store
        .select_pinned_fresh_deletion(owner(1), &request(&store, id, &[0xa3, 0xc1]))
        .unwrap();
    let worn = store
        .select_pinned_starter_role(realm(1), PROFILE, owner(1), id, 0)
        .unwrap();
    let asset = worn.role().live_starter();
    let item = asset.instances()[0];
    store
        .commit_pinned_starter_move(
            realm(1),
            PROFILE,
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
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
        Err(E::Stale)
    );
    assert_eq!(
        store
            .select_pinned_fresh_deletion(owner(1), &request(&store, id, &[0xa3, 0xc1]))
            .err(),
        Some(E::NotFresh)
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert_eq!(
        store
            .load_pinned_role(realm(1), PROFILE, owner(1), id)
            .unwrap()
            .revision(),
        1
    );
}

#[test]
fn same_selection_concurrency_and_both_revision_overflows_are_atomic() {
    let store = repo(8, 10);
    let id = birth(&store, owner(1), &[0xa3, 0xc1]);
    let selected = store
        .select_pinned_fresh_deletion(owner(1), &request(&store, id, &[0xa3, 0xc1]))
        .unwrap();
    let a = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        let one = s.spawn(|| {
            barrier.wait();
            store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected)
        });
        let two = s.spawn(|| {
            barrier.wait();
            store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected)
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
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap()
            .world_revision(),
        a.world_revision() + 1
    );
    for (world, roster) in [(u64::MAX - 1, 10), (8, u64::MAX - 1)] {
        let store = repo(world, roster);
        let id = birth(&store, owner(1), &[0xa3, 0xc1]);
        let row = store
            .load_pinned_role(realm(1), PROFILE, owner(1), id)
            .unwrap();
        let a = store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap();
        let selected = store
            .select_pinned_fresh_deletion(owner(1), &request(&store, id, &[0xa3, 0xc1]))
            .unwrap();
        assert_eq!(
            store.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
            Err(E::Overflow)
        );
        assert_eq!(
            store
                .load_pinned_role(realm(1), PROFILE, owner(1), id)
                .unwrap(),
            row
        );
        assert_eq!(
            store
                .observe_pinned_account(realm(1), PROFILE, owner(1))
                .unwrap(),
            a
        );
    }
}

#[test]
fn actual_committed_tutorial_excludes_fresh_deletion_and_cross_mode_is_closed() {
    let pinned = repo(8, 10);
    let id = birth(&pinned, owner(1), CJK);
    let req = request(&pinned, id, CJK);
    let selected = pinned.select_pinned_fresh_deletion(owner(1), &req).unwrap();
    let before = pinned
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();

    let ascii = MemoryNativeBirthRepository::new_synthetic(genesis(8, 10)).unwrap();
    let a = ascii.observe_account(realm(1), owner(1)).unwrap();
    let ascii_req = NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: a.world_revision(),
        expected_account_revision: a.roster_revision(),
        name: NativeAsciiRoleName::new(b"Fresh").unwrap(),
        job: 0,
        raw_branch: 0,
    };
    let candidate = ascii.plan_birth(owner(1), &ascii_req, 1766613600).unwrap();
    let ascii_id = ascii
        .commit_birth(owner(1), &candidate, a.wallet())
        .unwrap()
        .role()
        .identity()
        .id;
    let ascii_account = ascii.observe_account(realm(1), owner(1)).unwrap();
    let ascii_delete = FreshRoleDeletionRequest {
        realm: realm(1),
        character: ascii_id,
        exact_name: NativeAsciiRoleName::new(b"Fresh").unwrap(),
        expected_world_revision: ascii_account.world_revision(),
        expected_roster_revision: ascii_account.roster_revision(),
        expected_role_revision: 0,
    };
    assert_eq!(
        pinned.select_fresh_deletion(owner(1), &ascii_delete).err(),
        Some(E::Store(MemoryNativeBirthError::WrongNameMode))
    );
    assert_eq!(
        ascii.select_pinned_fresh_deletion(owner(1), &req).err(),
        Some(E::Store(MemoryNativeBirthError::WrongNameMode))
    );
    assert_eq!(
        ascii.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
        Err(E::WrongRepository)
    );
    let ascii_selected = ascii
        .select_fresh_deletion(owner(1), &ascii_delete)
        .unwrap();
    assert_eq!(
        pinned.commit_fresh_deletion(realm(1), owner(1), &ascii_selected),
        Err(E::WrongRepository)
    );
    assert_eq!(
        pinned
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert_eq!(
        ascii.observe_account(realm(1), owner(1)).unwrap(),
        ascii_account
    );

    let mut tutorial = pinned
        .start_pinned_tutorial(
            owner(1),
            MemoryPinnedTutorialStart {
                realm: realm(1),
                profile_id: PROFILE.to_owned(),
                character: id,
                expected_role_revision: 0,
                run: NonZeroU64::MIN,
                dungeon: 7115,
            },
        )
        .unwrap();
    tutorial
        .observe_loaded(tutorial.scope(), 53127, 0, 0)
        .unwrap();
    tutorial
        .observe_loaded(tutorial.scope(), 53130, 3, 0)
        .unwrap();
    tutorial
        .observe_settlement(tutorial.scope(), 53130, &[416, 417, 418, 419, 420])
        .unwrap();
    let proof = pinned
        .commit_pinned_tutorial(realm(1), PROFILE, owner(1), &tutorial)
        .unwrap();
    assert!(proof.role().tutorial_finished());
    assert_eq!(
        pinned.commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected),
        Err(E::Stale)
    );
    assert_eq!(
        pinned
            .select_pinned_fresh_deletion(owner(1), &request(&pinned, id, CJK))
            .err(),
        Some(E::NotFresh)
    );
    assert_eq!(
        &pinned
            .load_pinned_role(realm(1), PROFILE, owner(1), id)
            .unwrap(),
        proof.role()
    );
}

#[test]
fn deleting_last_protocol_id_does_not_reopen_id_space() {
    let mut seed = genesis(8, 10);
    seed.next_id = 65535;
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(seed, PROFILE).unwrap();
    let id = birth(&store, owner(1), NON_BMP);
    assert_eq!(id.get(), 65535);
    let selected = store
        .select_pinned_fresh_deletion(owner(1), &request(&store, id, NON_BMP))
        .unwrap();
    let receipt = store
        .commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected)
        .unwrap();
    assert_eq!(receipt.next_id(), 65536);
    assert!(receipt.account().roster().is_empty());
    let req = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: owner(1),
        expected_world_revision: receipt.account().world_revision(),
        expected_account_revision: receipt.account().roster_revision(),
        name: name(NON_BMP),
        job: 0,
        raw_branch: 0,
    };
    assert_eq!(
        store.plan_pinned_birth(owner(1), &req, 1766613600),
        Err(MemoryNativeBirthError::PinnedCandidate(
            dof100_domain::native_pinned_birth_candidate::NativePinnedBirthCandidateError::Roster(
                dof100_domain::native_pinned_roster::NativePinnedRosterError::Roster(
                    dof100_domain::NativeRosterError::IdExhausted
                )
            )
        ))
    );
}
