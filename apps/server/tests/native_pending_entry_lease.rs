use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
};
use dof100_server::{
    IssuedNativeSelection4List, NativeCreation5Outcome, NativeCreation5Service,
    NativeSelection4Error, NativeSelection4Service,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryNativePendingEntryError as E,
        MemoryNativeSelectionError as S, MemoryNativeSharedDocumentError as D,
        SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_shared_document::NativeFreshSharedDocument,
};
use std::{num::NonZeroU64, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;

fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}
fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn repo(wallet: Option<i32>) -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: 8,
            next_id: 100,
            configured_max: 5,
            accounts: vec![
                SyntheticBirthAccount {
                    owner: owner(1),
                    roster_revision: 10,
                    wallet: wallet.map(|amount| SyntheticCeraSeed {
                        amount,
                        revision: 7,
                    }),
                },
                SyntheticBirthAccount {
                    owner: owner(2),
                    roster_revision: 20,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 500,
                        revision: 9,
                    }),
                },
            ],
        },
        PROFILE,
    )
    .unwrap()
}
fn birth(repo: &MemoryNativeBirthRepository, who: AccountId, name: &[u8]) -> CharacterId {
    let service = NativeCreation5Service::new(repo);
    let selected = service
        .observe_trusted_character_list(realm(), PROFILE, who)
        .unwrap();
    let mut body = vec![1];
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body.extend([0, 0, 255, 0, 0, 0, 0, 0]);
    let NativeCreation5Outcome::Committed(committed) =
        service.create(who, &selected, &body, 1766613600).unwrap()
    else {
        panic!("actual birth required");
    };
    committed.receipt().role().identity().id
}

fn issue<'a>(
    repo: &'a MemoryNativeBirthRepository,
    who: AccountId,
) -> IssuedNativeSelection4List<'a> {
    let c5 = NativeCreation5Service::new(repo);
    let host = c5
        .observe_trusted_character_list(realm(), PROFILE, who)
        .unwrap();
    NativeSelection4Service::new(repo)
        .issue_ordinary_character_list(who, &host, 22)
        .unwrap()
}
fn initialize_document(repo: &MemoryNativeBirthRepository, who: AccountId) {
    let absent = repo
        .observe_fresh_shared_document(realm(), PROFILE, who)
        .unwrap();
    repo.save_fresh_shared_document(who, &absent, NativeFreshSharedDocument::genesis())
        .unwrap();
}
#[test]
fn one_account_pending_lease_never_takes_over_and_exact_release_cannot_evict_new() {
    let repo = repo(Some(70));
    let first = birth(&repo, owner(1), b"First");
    let second = birth(&repo, owner(1), &[0x95, 0x32, 0x82, 0x36]);
    let other = birth(&repo, owner(2), b"Other");
    initialize_document(&repo, owner(1));
    let service = NativeSelection4Service::new(&repo);
    let independent = NativeSelection4Service::new(&repo);
    let issued = issue(&repo, owner(1));
    let doc = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    let admission = service
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &doc)
        .unwrap();
    let second_admission = service
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[1, 0], &doc)
        .unwrap();
    let mut a = service
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let mut b = independent
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let r = service
        .reserve_pending_entry(owner(1), &mut a, &issued, &admission, &doc)
        .unwrap();
    assert_eq!(r.role().identity().id, first);
    assert_eq!(r.roster_index(), 0);
    assert_eq!(r.document_revision(), NonZeroU64::MIN);
    let repeat = independent
        .reserve_pending_entry(owner(1), &mut a, &issued, &admission, &doc)
        .unwrap();
    assert!(repeat.same_reservation(&r));
    assert_eq!(
        independent
            .reserve_pending_entry(owner(1), &mut b, &issued, &admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::BusyRole))
    );
    assert_eq!(
        independent
            .reserve_pending_entry(owner(1), &mut b, &issued, &second_admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::BusyAccount))
    );
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut a, &issued, &second_admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::ReturnToListRequired))
    );
    assert_eq!(
        service.return_pending_entry_to_list(owner(2), &mut a, &r),
        Err(NativeSelection4Error::Lease(E::WrongOwner))
    );
    // A different account can still reserve independently.
    let other_list = issue(&repo, owner(2));
    let other_doc = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(2))
        .unwrap();
    let other_admission = service
        .observe_document_confirmed_pending_admission(owner(2), &other_list, &[0, 0], &other_doc)
        .unwrap();
    let mut c = independent
        .open_pending_entry_connection(owner(2), &other_list)
        .unwrap();
    let other_r = independent
        .reserve_pending_entry(owner(2), &mut c, &other_list, &other_admission, &other_doc)
        .unwrap();
    assert_eq!(other_r.role().identity().id, other);
    service
        .return_pending_entry_to_list(owner(1), &mut a, &r)
        .unwrap();
    let replaced = independent
        .reserve_pending_entry(owner(1), &mut b, &issued, &admission, &doc)
        .unwrap();
    assert!(!replaced.same_reservation(&r));
    assert_eq!(
        service.return_pending_entry_to_list(owner(1), &mut b, &r),
        Err(NativeSelection4Error::Lease(E::StaleReservation))
    );
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut a, &issued, &second_admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::BusyAccount))
    );
    // Explicitly release the account before sequentially selecting the sibling.
    independent
        .return_pending_entry_to_list(owner(1), &mut b, &replaced)
        .unwrap();
    let new_second = service
        .reserve_pending_entry(owner(1), &mut a, &issued, &second_admission, &doc)
        .unwrap();
    assert_eq!(new_second.role().identity().id, second);
    assert_eq!(
        service.return_pending_entry_to_list(owner(1), &mut a, &repeat),
        Err(NativeSelection4Error::Lease(E::StaleReservation))
    );
    // Delayed cleanup of b's already returned connection cannot release a's sibling.
    drop(b);
    let mut replacement = service
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut replacement, &issued, &admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::BusyAccount))
    );
    // Drop a releases exactly its active sibling account token.
    drop(a);
    let new_lease = service
        .reserve_pending_entry(owner(1), &mut replacement, &issued, &second_admission, &doc)
        .unwrap();
    assert!(!new_lease.same_reservation(&new_second));
    drop(new_second);
    assert!(
        service
            .reserve_pending_entry(owner(1), &mut replacement, &issued, &second_admission, &doc)
            .unwrap()
            .same_reservation(&new_lease)
    );
    // Explicit return and reacquire the very same role on the same connection:
    // the old receipt cannot release the newer generation.
    service
        .return_pending_entry_to_list(owner(1), &mut replacement, &new_lease)
        .unwrap();
    let newest = service
        .reserve_pending_entry(owner(1), &mut replacement, &issued, &second_admission, &doc)
        .unwrap();
    assert!(!newest.same_reservation(&new_lease));
    assert_eq!(
        service.return_pending_entry_to_list(owner(1), &mut replacement, &new_lease),
        Err(NativeSelection4Error::Lease(E::StaleReservation))
    );
    independent
        .close_pending_entry_connection(owner(1), &mut replacement)
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut replacement, &issued, &second_admission, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::Closed))
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *admission.account()
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(2))
            .unwrap(),
        *other_admission.account()
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(1), first)
            .unwrap(),
        *admission.role()
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(1), second)
            .unwrap(),
        *second_admission.role()
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(2), other)
            .unwrap(),
        *other_admission.role()
    );
    assert_eq!(
        repo.observe_fresh_shared_document(realm(), PROFILE, owner(1))
            .unwrap()
            .revision(),
        doc.revision()
    );
}

#[test]
fn simultaneous_independent_connections_one_actual_pending_reservation() {
    let repo = repo(Some(70));
    birth(&repo, owner(1), b"Race");
    initialize_document(&repo, owner(1));
    let service = NativeSelection4Service::new(&repo);
    let independent = NativeSelection4Service::new(&repo);
    let issued = issue(&repo, owner(1));
    let doc = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    let admission = service
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &doc)
        .unwrap();
    let mut a = service
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let mut b = independent
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let barrier = Barrier::new(2);
    let (left, right) = thread::scope(|scope| {
        let l = scope.spawn(|| {
            barrier.wait();
            service.reserve_pending_entry(owner(1), &mut a, &issued, &admission, &doc)
        });
        let r = scope.spawn(|| {
            barrier.wait();
            independent.reserve_pending_entry(owner(1), &mut b, &issued, &admission, &doc)
        });
        (l.join().unwrap(), r.join().unwrap())
    });
    assert_eq!(left.is_ok() as usize + right.is_ok() as usize, 1);
    if let Ok(winner) = left {
        assert_eq!(right.err(), Some(NativeSelection4Error::Lease(E::BusyRole)));
        service
            .return_pending_entry_to_list(owner(1), &mut a, &winner)
            .unwrap();
        assert!(
            independent
                .reserve_pending_entry(owner(1), &mut b, &issued, &admission, &doc)
                .is_ok()
        );
    } else {
        assert_eq!(left.err(), Some(NativeSelection4Error::Lease(E::BusyRole)));
        independent
            .return_pending_entry_to_list(owner(1), &mut b, &right.unwrap())
            .unwrap();
        assert!(
            service
                .reserve_pending_entry(owner(1), &mut a, &issued, &admission, &doc)
                .is_ok()
        );
    }
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *admission.account()
    );
}

#[test]
fn simultaneous_sibling_connections_only_one_account_reservation_and_sequential_switch() {
    let repo = repo(Some(70));
    let first = birth(&repo, owner(1), b"RaceFirst");
    let second = birth(&repo, owner(1), b"RaceSecond");
    initialize_document(&repo, owner(1));
    let service = NativeSelection4Service::new(&repo);
    let independent = NativeSelection4Service::new(&repo);
    let issued = issue(&repo, owner(1));
    let doc = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    let a_role = service
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &doc)
        .unwrap();
    let b_role = independent
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[1, 0], &doc)
        .unwrap();
    let mut a = service
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let mut b = independent
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let gate = Barrier::new(2);
    let (left, right) = thread::scope(|scope| {
        let l = scope.spawn(|| {
            gate.wait();
            service.reserve_pending_entry(owner(1), &mut a, &issued, &a_role, &doc)
        });
        let r = scope.spawn(|| {
            gate.wait();
            independent.reserve_pending_entry(owner(1), &mut b, &issued, &b_role, &doc)
        });
        (l.join().unwrap(), r.join().unwrap())
    });
    assert_eq!(left.is_ok() as usize + right.is_ok() as usize, 1);
    if let Ok(winner) = left {
        assert_eq!(winner.role().identity().id, first);
        assert_eq!(
            right.err(),
            Some(NativeSelection4Error::Lease(E::BusyAccount))
        );
        service
            .return_pending_entry_to_list(owner(1), &mut a, &winner)
            .unwrap();
        let second_lease = independent
            .reserve_pending_entry(owner(1), &mut b, &issued, &b_role, &doc)
            .unwrap();
        assert_eq!(second_lease.role().identity().id, second);
        assert_eq!(
            service.return_pending_entry_to_list(owner(1), &mut a, &winner),
            Err(NativeSelection4Error::Lease(E::StaleReservation))
        );
        assert!(
            independent
                .reserve_pending_entry(owner(1), &mut b, &issued, &b_role, &doc)
                .unwrap()
                .same_reservation(&second_lease)
        );
    } else {
        assert_eq!(
            left.err(),
            Some(NativeSelection4Error::Lease(E::BusyAccount))
        );
        let winner = right.unwrap();
        assert_eq!(winner.role().identity().id, second);
        independent
            .return_pending_entry_to_list(owner(1), &mut b, &winner)
            .unwrap();
        let first_lease = service
            .reserve_pending_entry(owner(1), &mut a, &issued, &a_role, &doc)
            .unwrap();
        assert_eq!(first_lease.role().identity().id, first);
        assert_eq!(
            independent.return_pending_entry_to_list(owner(1), &mut b, &winner),
            Err(NativeSelection4Error::Lease(E::StaleReservation))
        );
        assert!(
            service
                .reserve_pending_entry(owner(1), &mut a, &issued, &a_role, &doc)
                .unwrap()
                .same_reservation(&first_lease)
        );
    }
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *a_role.account()
    );
}

#[test]
fn missing_document_foreign_proof_stale_doc_only_and_stale_role_never_reserve() {
    let repo1 = repo(Some(70));
    let repo2 = repo(Some(70));
    let first = birth(&repo1, owner(1), b"First");
    let service = NativeSelection4Service::new(&repo1);
    let foreign = NativeSelection4Service::new(&repo2);
    let absent_list = issue(&repo1, owner(1));
    let absent = repo1
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    let diagnostic = service
        .observe_pending_admission(owner(1), &absent_list, &[0, 0])
        .unwrap();
    let mut conn = service
        .open_pending_entry_connection(owner(1), &absent_list)
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &absent_list, &diagnostic, &absent)
            .err(),
        Some(NativeSelection4Error::Lease(E::DocumentNotConfirmed))
    );
    assert_eq!(
        foreign
            .open_pending_entry_connection(owner(1), &absent_list)
            .err(),
        Some(NativeSelection4Error::Lease(E::WrongRepository))
    );
    assert_eq!(
        service
            .open_pending_entry_connection(owner(2), &absent_list)
            .err(),
        Some(NativeSelection4Error::Lease(E::WrongOwner))
    );
    let doc = repo1
        .save_fresh_shared_document(owner(1), &absent, NativeFreshSharedDocument::genesis())
        .unwrap();
    let original = issue(&repo1, owner(1));
    let current = service
        .observe_document_confirmed_pending_admission(owner(1), &original, &[0, 0], &doc)
        .unwrap();
    let unrelated = issue(&repo1, owner(1));
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &unrelated, &current, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::WrongAdmission))
    );
    assert_eq!(
        foreign
            .reserve_pending_entry(owner(1), &mut conn, &original, &current, &doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::WrongRepository))
    );
    let foreign_doc = repo2
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &original, &current, &foreign_doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::Selection(
            S::SharedDocument(D::WrongRepository)
        )))
    );
    let r = service
        .reserve_pending_entry(owner(1), &mut conn, &original, &current, &doc)
        .unwrap();
    let doc2 = repo1
        .save_fresh_shared_document(owner(1), &doc, NativeFreshSharedDocument::genesis())
        .unwrap();
    assert_eq!(
        repo1
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *current.account()
    );
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &original, &current, &doc2)
            .err(),
        Some(NativeSelection4Error::Lease(E::Selection(
            S::SharedDocument(D::Stale)
        )))
    );
    let latest = issue(&repo1, owner(1));
    let new_admission = service
        .observe_document_confirmed_pending_admission(owner(1), &latest, &[0, 0], &doc2)
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &latest, &new_admission, &doc2)
            .err(),
        Some(NativeSelection4Error::Lease(E::ReturnToListRequired))
    );
    service
        .return_pending_entry_to_list(owner(1), &mut conn, &r)
        .unwrap();
    // A different actual role creation advances the complete list/world.
    birth(&repo1, owner(1), b"Second");
    let newest_doc = repo1
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service
            .reserve_pending_entry(owner(1), &mut conn, &latest, &new_admission, &newest_doc)
            .err(),
        Some(NativeSelection4Error::Lease(E::Selection(S::StaleList)))
    );
    let fresh = issue(&repo1, owner(1));
    let fresh_admission = service
        .observe_document_confirmed_pending_admission(owner(1), &fresh, &[0, 0], &newest_doc)
        .unwrap();
    let receipt = service
        .reserve_pending_entry(owner(1), &mut conn, &fresh, &fresh_admission, &newest_doc)
        .unwrap();
    assert_eq!(receipt.role().identity().id, first);
    assert_eq!(
        repo1
            .load_pinned_role(realm(), PROFILE, owner(1), first)
            .unwrap(),
        *current.role()
    );
    assert_eq!(
        repo1
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *fresh_admission.account()
    );
    let unknown_repo = repo(None);
    assert!(
        unknown_repo
            .issue_ordinary_selection_list(realm(), PROFILE, owner(1), 22)
            .is_err()
    );
    let ascii = MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(),
        world_revision: 1,
        next_id: 1,
        configured_max: 5,
        accounts: vec![SyntheticBirthAccount {
            owner: owner(1),
            roster_revision: 0,
            wallet: Some(SyntheticCeraSeed {
                amount: 0,
                revision: 1,
            }),
        }],
    })
    .unwrap();
    assert_eq!(
        ascii
            .issue_ordinary_selection_list(realm(), PROFILE, owner(1), 22)
            .err(),
        Some(S::Store(
            dof100_storage::memory_native_birth::MemoryNativeBirthError::WrongNameMode
        ))
    );
}
