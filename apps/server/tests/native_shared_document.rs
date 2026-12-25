use dof100_domain::{
    AccountId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
};
use dof100_server::{
    NativeCreation5Outcome, NativeCreation5Service, NativeSelection4Error, NativeSelection4Service,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryNativeSelectionError,
        MemoryNativeSharedDocumentError as D, SyntheticBirthAccount, SyntheticBirthRealm,
        SyntheticCeraSeed,
    },
    native_shared_document::{NativeFreshSharedDocument, NativeSharedDocumentRevision as R},
};
use std::{num::NonZeroU64, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}
fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn repository() -> MemoryNativeBirthRepository {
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
                    wallet: Some(SyntheticCeraSeed {
                        amount: 70,
                        revision: 7,
                    }),
                },
                SyntheticBirthAccount {
                    owner: owner(2),
                    roster_revision: 20,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 50,
                        revision: 2,
                    }),
                },
            ],
        },
        PROFILE,
    )
    .unwrap()
}
fn birth(repo: &MemoryNativeBirthRepository) -> dof100_domain::CharacterId {
    let svc = NativeCreation5Service::new(repo);
    let host = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let body = [0, 1, 0, 0, 0, b'A', 0, 0, 255, 0, 0, 0, 0, 0];
    let NativeCreation5Outcome::Committed(committed) =
        svc.create(owner(1), &host, &body, 1766613600).unwrap()
    else {
        panic!("actual birth required");
    };
    committed.receipt().role().identity().id
}

#[test]
fn canonical_document_contains_only_exact_source_genesis_and_rejects_unknown_json() {
    let document = NativeFreshSharedDocument::genesis();
    let raw = br#"{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}"#;
    assert_eq!(document.canonical_bytes(), raw);
    assert_eq!(
        NativeFreshSharedDocument::validate_canonical(raw).unwrap(),
        document
    );
    for bytes in [
        b"{}".as_slice(),
        b"null",
        b"",
        br#"{"Pending":{}}"#,
        br#"{"Mails":[{}]}"#,
    ] {
        assert!(NativeFreshSharedDocument::validate_canonical(bytes).is_err());
    }
    let text = std::str::from_utf8(raw).unwrap();
    for invalid in [
        text.replace("\"NextId\":1", "\"NextId\":2"),
        text.replace("\"Mails\":[]", "\"Mails\":null"),
        text.replace("\"Festivals\":{}", "\"Festivals\":{\"x\":{}}"),
        text.replace("\"BotGoldPool\":5000000000", "\"BotGoldPool\":0"),
        format!("{} ", text),
    ] {
        assert!(NativeFreshSharedDocument::validate_canonical(invalid.as_bytes()).is_err());
    }
}

#[test]
fn actual_scope_cas_and_same_list_document_pending_gate_preserve_role_and_wallet() {
    let repo = repository();
    let foreign = repository();
    let id = birth(&repo);
    let role = repo
        .load_pinned_role(realm(), PROFILE, owner(1), id)
        .unwrap();
    let actual_account = repo
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    let c5 = NativeCreation5Service::new(&repo);
    let svc = NativeSelection4Service::new(&repo);
    let host = c5
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let missing_list = svc
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    let absent = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(missing_list.list().document_revision(), R::FreshAbsent);
    assert_eq!(absent.revision(), R::FreshAbsent);
    assert_eq!(absent.document(), None);
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &missing_list, &[0, 0], &absent)
            .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::NotSaved)
        ))
    );
    assert_eq!(
        svc.observe_pending_admission(owner(1), &missing_list, &[0, 0])
            .unwrap()
            .confirmed_document_revision(),
        None
    );
    let typed = NativeFreshSharedDocument::genesis();
    assert_eq!(
        foreign
            .save_fresh_shared_document(owner(1), &absent, typed)
            .err(),
        Some(D::WrongRepository)
    );
    assert_eq!(
        repo.save_fresh_shared_document(owner(2), &absent, typed)
            .err(),
        Some(D::WrongOwner)
    );
    let saved = repo
        .save_fresh_shared_document(owner(1), &absent, typed)
        .unwrap();
    assert_eq!(saved.revision(), R::Present(NonZeroU64::MIN));
    assert_eq!(saved.document(), Some(typed));
    assert_eq!(
        repo.save_fresh_shared_document(owner(1), &absent, typed)
            .err(),
        Some(D::Stale)
    );
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &missing_list, &[0, 0], &saved)
            .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::Stale)
        ))
    );
    let issued = svc
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    let pending = svc
        .observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &saved)
        .unwrap();
    assert_eq!(pending.confirmed_document_revision(), Some(NonZeroU64::MIN));
    assert!(pending.belongs_to(issued.list()));
    assert_eq!(pending.role(), &role);
    let other_account = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(2))
        .unwrap();
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(
            owner(1),
            &issued,
            &[0, 0],
            &other_account
        )
        .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::WrongOwner)
        ))
    );
    let foreign_doc = foreign
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &foreign_doc)
            .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::WrongRepository)
        ))
    );
    let saved2 = repo
        .save_fresh_shared_document(owner(1), &saved, typed)
        .unwrap();
    assert_eq!(saved2.revision(), R::Present(NonZeroU64::new(2).unwrap()));
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &saved2)
            .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::Stale)
        ))
    );
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &issued, &[0, 0], &saved)
            .err(),
        Some(NativeSelection4Error::Storage(
            MemoryNativeSelectionError::SharedDocument(D::Stale)
        ))
    );
    let current = svc
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    assert_eq!(
        svc.observe_document_confirmed_pending_admission(owner(1), &current, &[0, 0], &saved2)
            .unwrap()
            .confirmed_document_revision(),
        Some(NonZeroU64::new(2).unwrap())
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        role
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        actual_account
    );
}

#[test]
fn two_actual_saves_from_one_observation_publish_once_and_role_changes_block_old_doc() {
    let repo = repository();
    let absent = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    let barrier = Barrier::new(2);
    let typed = NativeFreshSharedDocument::genesis();
    let outcomes = thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            repo.save_fresh_shared_document(owner(1), &absent, typed)
        });
        let b = scope.spawn(|| {
            barrier.wait();
            repo.save_fresh_shared_document(owner(1), &absent, typed)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|x| x.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|x| matches!(x, Err(D::Stale)))
            .count(),
        1
    );
    let saved = repo
        .observe_fresh_shared_document(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(saved.revision(), R::Present(NonZeroU64::MIN));
    let id = birth(&repo);
    let role = repo
        .load_pinned_role(realm(), PROFILE, owner(1), id)
        .unwrap();
    assert_eq!(
        repo.save_fresh_shared_document(owner(1), &saved, typed)
            .err(),
        Some(D::Stale)
    );
    assert_eq!(
        repo.observe_fresh_shared_document(realm(), PROFILE, owner(1))
            .unwrap()
            .revision(),
        R::Present(NonZeroU64::MIN)
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        role
    );
}
