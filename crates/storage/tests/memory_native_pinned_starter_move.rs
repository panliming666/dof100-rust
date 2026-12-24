use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveError, StarterMoveRequest, StarterMoveTarget as Target},
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthError, MemoryNativeBirthRepository, MemoryPinnedTutorialStart,
        MemoryStarterMoveError as E, NativePinnedMemoryStarterSelection, SyntheticBirthAccount,
        SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_birth_codec::NativeBirthCodecError,
    native_pinned_birth_codec::{NativePinnedBirthCodec, NativePinnedBirthCodecError},
};
use std::{num::NonZeroU64, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}
fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn repo(world: u64) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: world,
            next_id: 100,
            configured_max: 50,
            accounts: vec![
                SyntheticBirthAccount {
                    owner: owner(1),
                    roster_revision: 10,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 123,
                        revision: 5,
                    }),
                },
                SyntheticBirthAccount {
                    owner: owner(2),
                    roster_revision: 20,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 456,
                        revision: 6,
                    }),
                },
            ],
        },
        PROFILE,
    )
    .unwrap()
}
fn birth(
    store: &MemoryNativeBirthRepository,
    who: AccountId,
    name: &[u8],
    job: u8,
    branch: u8,
) -> CharacterId {
    let before = store.observe_pinned_account(realm(), PROFILE, who).unwrap();
    let r = NativePinnedRosterRequest {
        realm: realm(),
        profile_id: PROFILE.to_owned(),
        owner: who,
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            name,
        )
        .unwrap(),
        job,
        raw_branch: branch,
    };
    let candidate = store.plan_pinned_birth(who, &r, 1766613600).unwrap();
    store
        .commit_pinned_birth(who, &candidate, before.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}
fn request(
    selected: &NativePinnedMemoryStarterSelection<'_>,
    index: usize,
    target: Target,
) -> StarterMoveRequest {
    let assets = selected.role().live_starter();
    let row = assets.instances()[index];
    StarterMoveRequest {
        scope: assets.scope(),
        local_id: row.local_id,
        item: row.item,
        source: row.position,
        target,
    }
}
fn select(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    rev: u64,
) -> NativePinnedMemoryStarterSelection<'_> {
    store
        .select_pinned_starter_role(realm(), PROFILE, owner(1), id, rev)
        .unwrap()
}

#[test]
fn all_77_real_births_roundtrip_six_instances_and_preserve_authoritative_state() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut tested = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let store = repo(1);
            let id = birth(&store, owner(1), CJK, job as u8, branch);
            let other_id = birth(&store, owner(2), NON_BMP, 0, 0);
            let prior = store
                .load_pinned_role(realm(), PROFILE, owner(1), id)
                .unwrap();
            let other = store
                .load_pinned_role(realm(), PROFILE, owner(2), other_id)
                .unwrap();
            let account = store
                .observe_pinned_account(realm(), PROFILE, owner(1))
                .unwrap();
            let other_account = store
                .observe_pinned_account(realm(), PROFILE, owner(2))
                .unwrap();
            let codec = NativePinnedBirthCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
            assert!(codec.encode(&prior).is_ok());
            let initial = *prior.live_starter().instances();
            assert_eq!(prior.identity().name.raw(), CJK);
            assert_eq!(other.identity().name.raw(), NON_BMP);
            assert_eq!(&initial, prior.items().instances());
            for index in 0..6 {
                let selected = select(&store, id, index as u64);
                let receipt = store
                    .commit_pinned_starter_move(
                        realm(),
                        PROFILE,
                        owner(1),
                        &selected,
                        request(&selected, index, Target::AutoBag),
                    )
                    .unwrap();
                assert_eq!(receipt.movement().to, Position::Bag(9 + index as u16));
                assert_eq!(receipt.previous_role_revision(), index as u64);
                assert_eq!(
                    receipt.role().live_starter().scope().revision,
                    index as u64 + 1
                );
                assert_eq!(
                    &store
                        .load_pinned_role(realm(), PROFILE, owner(1), id)
                        .unwrap(),
                    receipt.role()
                );
                assert_eq!(
                    codec.encode(receipt.role()),
                    Err(NativePinnedBirthCodecError::Codec(
                        NativeBirthCodecError::NotFreshBirth
                    ))
                );
            }
            for (index, row) in initial.iter().enumerate() {
                let Position::Worn(slot) = row.position else {
                    panic!("birth wore six");
                };
                let selected = select(&store, id, 6 + index as u64);
                let target = if index % 2 == 0 {
                    Target::AutoWear
                } else {
                    Target::EmptyActor(slot.actor_slot())
                };
                let result = store
                    .commit_pinned_starter_move(
                        realm(),
                        PROFILE,
                        owner(1),
                        &selected,
                        request(&selected, index, target),
                    )
                    .unwrap();
                assert_eq!(result.movement().to, row.position);
            }
            let final_role = store
                .load_pinned_role(realm(), PROFILE, owner(1), id)
                .unwrap();
            assert_eq!(final_role.revision(), 12);
            assert_eq!(final_role.live_starter().scope().revision, 12);
            assert_eq!(final_role.live_starter().instances(), &initial);
            assert_eq!(
                final_role.live_starter().next_instance(),
                prior.live_starter().next_instance()
            );
            assert_eq!(final_role.items(), prior.items());
            assert_eq!(final_role.birth_profile(), prior.birth_profile());
            assert_eq!(final_role.identity(), prior.identity());
            assert_eq!(final_role.native_quests(), prior.native_quests());
            assert_eq!(final_role.tutorial_finished(), prior.tutorial_finished());
            assert_eq!(
                store
                    .load_pinned_role(realm(), PROFILE, owner(2), other_id)
                    .unwrap(),
                other
            );
            let after_account = store
                .observe_pinned_account(realm(), PROFILE, owner(1))
                .unwrap();
            let after_other = store
                .observe_pinned_account(realm(), PROFILE, owner(2))
                .unwrap();
            assert_eq!(
                after_account.world_revision(),
                account.world_revision() + 12
            );
            assert_eq!(after_account.wallet(), account.wallet());
            assert_eq!(after_account.roster_revision(), account.roster_revision());
            assert_eq!(after_account.roster(), account.roster());
            assert_eq!(after_other.wallet(), other_account.wallet());
            assert_eq!(
                after_other.roster_revision(),
                other_account.roster_revision()
            );
            assert_eq!(after_other.roster(), other_account.roster());
            assert_eq!(
                birth(&store, owner(1), b"Next", 0, 0).get(),
                other_id.get() + 1
            );
            tested += 1;
        }
    }
    assert_eq!(tested, 77);
}

#[test]
fn actual_tutorial_role_revision_is_not_the_live_asset_revision() {
    let store = repo(1);
    let id = birth(&store, owner(1), CJK, 0, 0);
    let selection = select(&store, id, 0);
    let stale = request(&selection, 0, Target::AutoBag);
    let mut tutorial = store
        .start_pinned_tutorial(
            owner(1),
            MemoryPinnedTutorialStart {
                realm: realm(),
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
    let proof = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(1), &tutorial)
        .unwrap();
    assert_eq!(proof.role().revision(), 1);
    assert_eq!(proof.role().live_starter().scope().revision, 0);
    let codec = NativePinnedBirthCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    assert_eq!(
        codec.encode(proof.role()),
        Err(NativePinnedBirthCodecError::Codec(
            NativeBirthCodecError::NotFreshBirth
        ))
    );
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &selection, stale),
        Err(E::StaleRole)
    );
    let new_selection = select(&store, id, 1);
    let mut wrong = request(&new_selection, 0, Target::AutoBag);
    wrong.scope.revision = 1;
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &new_selection, wrong),
        Err(E::Domain(StarterMoveError::Stale))
    );
    let moved = store
        .commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(1),
            &new_selection,
            request(&new_selection, 0, Target::AutoBag),
        )
        .unwrap();
    assert_eq!(moved.role().revision(), 2);
    assert_eq!(moved.role().live_starter().scope().revision, 1);
    assert!(moved.role().tutorial_finished());
}

#[test]
fn wrong_repository_owner_position_and_occupied_target_leave_state_untouched() {
    let store = repo(1);
    let other_store = repo(1);
    let id = birth(&store, owner(1), NON_BMP, 0, 0);
    let other_id = birth(&other_store, owner(1), NON_BMP, 0, 0);
    let selected = select(&store, id, 0);
    let other = select(&other_store, other_id, 0);
    assert_eq!(
        store
            .select_pinned_starter_role(realm(), PROFILE, owner(2), id, 0)
            .err(),
        Some(E::Store(MemoryNativeBirthError::RoleNotFound))
    );
    let before = store
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    let r = request(&selected, 0, Target::EmptyBag(3));
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &other, r),
        Err(E::WrongRepository)
    );
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(2), &selected, r),
        Err(E::WrongRole)
    );
    let mut wrong = r;
    wrong.local_id = selected.role().live_starter().instances()[1].local_id;
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &selected, wrong),
        Err(E::Domain(StarterMoveError::IdentityChanged))
    );
    wrong = r;
    wrong.source = Position::Bag(9);
    assert_eq!(
        store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &selected, wrong),
        Err(E::Domain(StarterMoveError::IdentityChanged))
    );
    assert_eq!(
        store.commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(1),
            &selected,
            request(&selected, 0, Target::EmptyBag(41))
        ),
        Err(E::Domain(StarterMoveError::IllegalBagSlot))
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        before
    );
    store
        .commit_pinned_starter_move(realm(), PROFILE, owner(1), &selected, r)
        .unwrap();
    let selected = select(&store, id, 1);
    let current = store
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        store.commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(1),
            &selected,
            request(&selected, 1, Target::EmptyBag(3))
        ),
        Err(E::Domain(StarterMoveError::OccupiedDestination))
    );
    assert_eq!(
        store.commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(1),
            &selected,
            request(&selected, 0, Target::EmptyActor(15))
        ),
        Err(E::Domain(StarterMoveError::WrongActorSlot))
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        current
    );
    assert_eq!(
        &store
            .load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        selected.role()
    );
}

#[test]
fn actual_writer_lock_allows_only_one_move_from_same_version_and_rejects_overflow() {
    let store = repo(1);
    let id = birth(&store, owner(1), CJK, 0, 0);
    let a = select(&store, id, 0);
    let b = select(&store, id, 0);
    let ra = request(&a, 0, Target::AutoBag);
    let rb = request(&b, 1, Target::AutoBag);
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        let one = s.spawn(|| {
            barrier.wait();
            store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &a, ra)
        });
        let two = s.spawn(|| {
            barrier.wait();
            store.commit_pinned_starter_move(realm(), PROFILE, owner(1), &b, rb)
        });
        let results = [one.join().unwrap(), two.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| r.as_ref().err() == Some(&E::StaleRole))
                .count(),
            1
        );
    });
    let role = store
        .load_pinned_role(realm(), PROFILE, owner(1), id)
        .unwrap();
    assert_eq!(role.revision(), 1);
    assert_eq!(role.live_starter().scope().revision, 1);
    let store = repo(u64::MAX - 1);
    let id = birth(&store, owner(1), CJK, 0, 0);
    let selected = select(&store, id, 0);
    assert_eq!(
        store.commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(1),
            &selected,
            request(&selected, 0, Target::AutoBag)
        ),
        Err(E::Overflow)
    );
    assert_eq!(
        &store
            .load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        selected.role()
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap()
            .world_revision(),
        u64::MAX
    );
}

#[test]
fn exact_profile_and_mode_are_required_and_no_alternate_state_is_created() {
    let pinned = repo(1);
    let id = birth(&pinned, owner(1), NON_BMP, 0, 0);
    let before = pinned
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    let selection = select(&pinned, id, 0);
    let req = request(&selection, 0, Target::AutoBag);
    let ascii = MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(),
        world_revision: 1,
        next_id: 100,
        configured_max: 50,
        accounts: vec![SyntheticBirthAccount {
            owner: owner(1),
            roster_revision: 10,
            wallet: None,
        }],
    })
    .unwrap();
    assert_eq!(
        ascii
            .select_pinned_starter_role(realm(), PROFILE, owner(1), id, 0)
            .err(),
        Some(E::Store(MemoryNativeBirthError::WrongNameMode))
    );
    assert_eq!(
        pinned.select_starter_role(realm(), owner(1), id, 0).err(),
        Some(E::Store(MemoryNativeBirthError::WrongNameMode))
    );
    assert_eq!(
        pinned
            .select_pinned_starter_role(realm(), "windows-nls", owner(1), id, 0)
            .err(),
        Some(E::Store(MemoryNativeBirthError::PinnedProfile(
            NativeEncodedNameError::UnsupportedProfile
        )))
    );
    assert_eq!(
        pinned.commit_pinned_starter_move(realm(), "windows-nls", owner(1), &selection, req),
        Err(E::Store(MemoryNativeBirthError::PinnedProfile(
            NativeEncodedNameError::UnsupportedProfile
        )))
    );
    assert_eq!(
        ascii.commit_pinned_starter_move(realm(), PROFILE, owner(1), &selection, req),
        Err(E::WrongRepository)
    );
    let mut wrong = req;
    wrong.scope.owner = owner(2);
    assert_eq!(
        pinned.commit_pinned_starter_move(realm(), PROFILE, owner(1), &selection, wrong),
        Err(E::WrongRole)
    );
    assert_eq!(
        pinned
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert_eq!(
        &pinned
            .load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        selection.role()
    );
    let receipt = pinned
        .commit_pinned_starter_move(realm(), PROFILE, owner(1), &selection, req)
        .unwrap();
    assert_eq!(receipt.role().identity().name.raw(), NON_BMP);
    assert_eq!(receipt.world_revision(), before.world_revision() + 1);
}
