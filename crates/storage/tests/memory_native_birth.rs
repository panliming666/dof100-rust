use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterError,
    NativeRosterRequest, native_birth_candidate::NativeBirthCandidateError,
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError as E, MemoryNativeBirthRepository, SyntheticBirthAccount,
    SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::{
    num::NonZeroU64,
    sync::{Arc, Barrier},
    thread,
};

const NOW: i64 = 1766613600;

fn realm(id: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(id).unwrap())
}
fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn id(value: u64) -> CharacterId {
    CharacterId::new(value).unwrap()
}
fn wallet(amount: i32, revision: u64) -> Option<SyntheticCeraSeed> {
    Some(SyntheticCeraSeed { amount, revision })
}

fn genesis(
    amount: Option<SyntheticCeraSeed>,
    configured_max: i32,
    next_id: i32,
) -> SyntheticBirthRealm {
    SyntheticBirthRealm {
        realm: realm(1),
        world_revision: 8,
        next_id,
        configured_max,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 10,
                wallet: amount,
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 20,
                wallet: wallet(500, 1),
            },
        ],
    }
}

fn repo(amount: Option<SyntheticCeraSeed>) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_synthetic(genesis(amount, 32, 100)).unwrap()
}

fn request(
    store: &MemoryNativeBirthRepository,
    who: AccountId,
    raw: &[u8],
    job: u8,
    raw_branch: u8,
) -> NativeRosterRequest {
    let current = store.observe_account(realm(1), who).unwrap();
    NativeRosterRequest {
        realm: realm(1),
        owner: who,
        expected_world_revision: current.world_revision(),
        expected_account_revision: current.roster_revision(),
        name: NativeAsciiRoleName::new(raw).unwrap(),
        job,
        raw_branch,
    }
}

#[test]
fn two_actual_births_inherit_known_zero_positive_and_max_wallet_without_minting() {
    for amount in [0, 1200, i32::MAX] {
        let store = repo(wallet(amount, 7));
        for (index, raw) in [b"One".as_slice(), b"Two".as_slice()]
            .into_iter()
            .enumerate()
        {
            let before = store.observe_account(realm(1), owner(1)).unwrap();
            let req = request(&store, owner(1), raw, 11, 4);
            let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
            assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
            let receipt = store
                .commit_birth(owner(1), &candidate, before.wallet())
                .unwrap();
            let role = receipt.role();
            assert_eq!(role.identity(), candidate.allocation().member());
            assert_eq!(role.revision(), 0);
            assert_eq!(role.identity().id.get(), 100 + index as u64);
            assert_eq!(usize::from(role.identity().slot), index);
            assert_eq!(role.birth_profile(), candidate.profile());
            assert_eq!(role.items(), candidate.items());
            assert_eq!(role.items().next_instance().get(), 7);
            assert_eq!(role.birth_profile().gold(), 0);
            assert!(role.native_quests().raw_accepted().is_empty());
            assert!(role.native_quests().raw_completed().is_empty());
            assert_eq!(receipt.account().wallet(), before.wallet());
            let observed = receipt.account().wallet().unwrap();
            assert_eq!(
                (
                    observed.realm(),
                    observed.owner(),
                    observed.amount(),
                    observed.revision()
                ),
                (realm(1), owner(1), amount, 7)
            );
            assert_eq!(
                receipt.account().world_revision(),
                before.world_revision() + 1
            );
            assert_eq!(
                receipt.account().roster_revision(),
                before.roster_revision() + 1
            );
            assert_eq!(usize::from(receipt.roster_index()), index);
            assert_eq!(receipt.next_id(), 101 + index as u32);
            assert_eq!(receipt.account().roster().get(index), Some(role.identity()));
            assert_eq!(
                store
                    .load_role(realm(1), owner(1), role.identity().id)
                    .unwrap(),
                *role
            );
            assert_eq!(
                &store.observe_account(realm(1), owner(1)).unwrap(),
                receipt.account()
            );
        }
        let other = store.observe_account(realm(1), owner(2)).unwrap();
        assert_eq!(other.roster_revision(), 20);
        assert_eq!(other.wallet().unwrap().amount(), 500);
        assert_eq!(other.wallet().unwrap().revision(), 1);
        assert!(other.roster().is_empty());
    }
}

#[test]
fn every_original_career_and_alias_is_a_real_memory_commit() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut total = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let store = repo(wallet(0, 0));
            let req = request(&store, owner(1), b"Fresh", job as u8, branch);
            let cera = store.observe_account(realm(1), owner(1)).unwrap().wallet();
            let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
            let receipt = store.commit_birth(owner(1), &candidate, cera).unwrap();
            assert_eq!(receipt.role().birth_profile(), candidate.profile());
            assert_eq!(
                (
                    receipt.role().identity().birth_career.job(),
                    receipt.role().identity().birth_career.branch()
                ),
                (job as u8, branch)
            );
            assert_eq!(receipt.role().items().instances().len(), 6);
            skills += receipt.role().birth_profile().career().skills().len();
            total += 1;
        }
    }
    assert_eq!((total, skills), (77, 970));
    for job in [9, 10] {
        let store = repo(wallet(0, 0));
        let req = request(&store, owner(1), b"Alias", job, 1);
        let cera = store.observe_account(realm(1), owner(1)).unwrap().wallet();
        let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
        let receipt = store.commit_birth(owner(1), &candidate, cera).unwrap();
        assert_eq!(receipt.role().identity().birth_career.branch(), 0);
        assert_eq!(receipt.role().birth_profile().career().branch(), 0);
        assert_eq!(receipt.role().items().branch(), 0);
    }
}

#[test]
fn absent_wallet_is_not_zero_and_failure_does_not_publish_role() {
    let store = repo(None);
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let req = request(&store, owner(1), b"NoWallet", 0, 0);
    let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
    assert_eq!(
        store.commit_birth(owner(1), &candidate, None),
        Err(E::UnknownWallet)
    );
    assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
    assert_eq!(
        store.load_role(realm(1), owner(1), id(100)),
        Err(E::RoleNotFound)
    );
    assert_eq!(store.plan_birth(owner(1), &req, NOW).unwrap(), candidate);
    let other_before = store.observe_account(realm(1), owner(2)).unwrap();
    let other = request(&store, owner(2), b"Known", 0, 0);
    let other = store.plan_birth(owner(2), &other, NOW).unwrap();
    let receipt = store
        .commit_birth(owner(2), &other, other_before.wallet())
        .unwrap();
    assert_eq!(receipt.role().identity().id.get(), 100);
}

#[test]
fn wallet_mismatch_scope_revision_amount_and_missing_proof_never_publish() {
    let store = repo(wallet(1000, 7));
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let req = request(&store, owner(1), b"Fresh", 0, 1);
    let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
    let other = store.observe_account(realm(1), owner(2)).unwrap().wallet();
    let stale = repo(wallet(1000, 6))
        .observe_account(realm(1), owner(1))
        .unwrap()
        .wallet();
    let different = repo(wallet(1001, 7))
        .observe_account(realm(1), owner(1))
        .unwrap()
        .wallet();
    let mut wrong_realm = genesis(wallet(1000, 7), 32, 100);
    wrong_realm.realm = realm(2);
    let wrong_realm = MemoryNativeBirthRepository::new_synthetic(wrong_realm)
        .unwrap()
        .observe_account(realm(2), owner(1))
        .unwrap()
        .wallet();
    for proof in [None, other, stale, different, wrong_realm] {
        assert_eq!(
            store.commit_birth(owner(1), &candidate, proof),
            Err(E::WalletMismatch)
        );
        assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), before);
        assert_eq!(
            store.load_role(realm(1), owner(1), id(100)),
            Err(E::RoleNotFound)
        );
    }
    assert_eq!(
        store.commit_birth(owner(2), &candidate, before.wallet()),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::WrongOwner
        )))
    );
    let receipt = store
        .commit_birth(owner(1), &candidate, before.wallet())
        .unwrap();
    assert_eq!(receipt.role().identity().id.get(), 100);
}

#[test]
fn stale_world_or_account_and_duplicate_name_leave_next_id_and_actual_state_unchanged() {
    let store = repo(wallet(100, 7));
    let first_req = request(&store, owner(1), b"Hero", 0, 0);
    let stale_req = request(&store, owner(1), b"Stale", 0, 1);
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let first = store.plan_birth(owner(1), &first_req, NOW).unwrap();
    let stale = store.plan_birth(owner(1), &stale_req, NOW).unwrap();
    let receipt = store
        .commit_birth(owner(1), &first, before.wallet())
        .unwrap();
    assert_eq!(receipt.role().identity().id.get(), 100);
    let after = store.observe_account(realm(1), owner(1)).unwrap();
    for item in [&first, &stale] {
        assert_eq!(
            store.commit_birth(owner(1), item, after.wallet()),
            Err(E::Candidate(NativeBirthCandidateError::Roster(
                NativeRosterError::StaleVersion
            )))
        );
        assert_eq!(store.observe_account(realm(1), owner(1)).unwrap(), after);
    }
    let duplicate = request(&store, owner(2), b"hERO", 11, 4);
    assert_eq!(
        store.plan_birth(owner(2), &duplicate, NOW),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::NameTaken
        )))
    );
    let next = request(&store, owner(1), b"Next", 0, 1);
    let next = store.plan_birth(owner(1), &next, NOW).unwrap();
    assert_eq!(
        store
            .commit_birth(owner(1), &next, after.wallet())
            .unwrap()
            .role()
            .identity()
            .id
            .get(),
        101
    );
}

#[test]
fn concurrent_name_race_has_one_real_publication_and_no_id_burn() {
    let store = Arc::new(repo(wallet(100, 7)));
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for (who, raw) in [
        (owner(1), b"RACE".as_slice()),
        (owner(2), b"race".as_slice()),
    ] {
        let req = request(&store, who, raw, 0, 0);
        let proof = store.observe_account(realm(1), who).unwrap().wallet();
        let candidate = store.plan_birth(who, &req, NOW).unwrap();
        let store = Arc::clone(&store);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            store.commit_birth(who, &candidate, proof)
        }));
    }
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    let failure = results.iter().find(|r| r.is_err()).unwrap();
    assert_eq!(
        failure,
        &Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::StaleVersion
        )))
    );
    let one = store.observe_account(realm(1), owner(1)).unwrap();
    let two = store.observe_account(realm(1), owner(2)).unwrap();
    assert_eq!(one.roster().len() + two.roster().len(), 1);
    assert_eq!((one.world_revision(), two.world_revision()), (9, 9));
    assert_eq!(
        (
            one.wallet().unwrap().amount(),
            two.wallet().unwrap().amount()
        ),
        (100, 500)
    );
    let next = request(&store, owner(1), b"Another", 0, 0);
    let next = store.plan_birth(owner(1), &next, NOW).unwrap();
    assert_eq!(
        store
            .commit_birth(owner(1), &next, one.wallet())
            .unwrap()
            .role()
            .identity()
            .id
            .get(),
        101
    );
}

#[test]
fn owner_scoped_load_and_roster_never_return_another_roles_record() {
    let store = repo(wallet(100, 7));
    let req = request(&store, owner(1), b"Private", 0, 0);
    let proof = store.observe_account(realm(1), owner(1)).unwrap().wallet();
    let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
    let receipt = store.commit_birth(owner(1), &candidate, proof).unwrap();
    let role_id = receipt.role().identity().id;
    assert_eq!(
        store.load_role(realm(1), owner(2), role_id),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.load_role(realm(2), owner(1), role_id),
        Err(E::WrongRealm)
    );
    assert_eq!(
        store.load_role(realm(1), owner(3), role_id),
        Err(E::UnknownAccount)
    );
    assert!(
        store
            .observe_account(realm(1), owner(2))
            .unwrap()
            .roster()
            .is_empty()
    );
    assert_eq!(
        store.observe_account(realm(1), owner(1)).unwrap().roster(),
        &[receipt.role().identity().clone()]
    );
}

#[test]
fn invalid_genesis_full_roster_and_exhaustion_never_create_anything_extra() {
    assert!(matches!(
        MemoryNativeBirthRepository::new_synthetic(genesis(wallet(-1, 0), 50, 100)),
        Err(E::InvalidGenesis)
    ));
    let mut duplicates = genesis(wallet(0, 0), 50, 100);
    duplicates.accounts.push(duplicates.accounts[0]);
    assert!(matches!(
        MemoryNativeBirthRepository::new_synthetic(duplicates),
        Err(E::InvalidGenesis)
    ));
    let full = MemoryNativeBirthRepository::new_synthetic(genesis(wallet(0, 0), 0, 100)).unwrap();
    let req = request(&full, owner(1), b"Full", 0, 0);
    assert_eq!(
        full.plan_birth(owner(1), &req, NOW),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::RosterFull
        )))
    );
    assert!(
        full.observe_account(realm(1), owner(1))
            .unwrap()
            .roster()
            .is_empty()
    );
    let exhausted =
        MemoryNativeBirthRepository::new_synthetic(genesis(wallet(0, 0), 50, 65535)).unwrap();
    let req = request(&exhausted, owner(1), b"Last", 0, 0);
    let proof = exhausted
        .observe_account(realm(1), owner(1))
        .unwrap()
        .wallet();
    let candidate = exhausted.plan_birth(owner(1), &req, NOW).unwrap();
    let last = exhausted.commit_birth(owner(1), &candidate, proof).unwrap();
    assert_eq!(last.role().identity().id.get(), 65535);
    assert_eq!(last.next_id(), 65536);
    let after = exhausted.observe_account(realm(1), owner(1)).unwrap();
    let req = request(&exhausted, owner(1), b"NoMore", 0, 0);
    assert_eq!(
        exhausted.plan_birth(owner(1), &req, NOW),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::IdExhausted
        )))
    );
    assert_eq!(
        exhausted.observe_account(realm(1), owner(1)).unwrap(),
        after
    );
}

#[test]
fn stale_account_version_and_changed_same_version_allocation_fail_before_publication() {
    let source = repo(wallet(100, 7));
    let req = request(&source, owner(1), b"Fresh", 0, 0);
    let candidate = source.plan_birth(owner(1), &req, NOW).unwrap();
    let mut genesis_account = genesis(wallet(100, 7), 32, 100);
    genesis_account.accounts[0].roster_revision = 11;
    let changed_account = MemoryNativeBirthRepository::new_synthetic(genesis_account).unwrap();
    let before = changed_account.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        changed_account.commit_birth(owner(1), &candidate, before.wallet()),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::StaleVersion
        )))
    );
    assert_eq!(
        changed_account.observe_account(realm(1), owner(1)).unwrap(),
        before
    );
    let changed_id =
        MemoryNativeBirthRepository::new_synthetic(genesis(wallet(100, 7), 32, 101)).unwrap();
    let before = changed_id.observe_account(realm(1), owner(1)).unwrap();
    assert_eq!(
        changed_id.commit_birth(owner(1), &candidate, before.wallet()),
        Err(E::Candidate(NativeBirthCandidateError::AllocationChanged))
    );
    assert_eq!(
        changed_id.observe_account(realm(1), owner(1)).unwrap(),
        before
    );
    let proof = source.observe_account(realm(1), owner(1)).unwrap().wallet();
    assert_eq!(
        source
            .commit_birth(owner(1), &candidate, proof)
            .unwrap()
            .role()
            .identity()
            .id
            .get(),
        100
    );
}
