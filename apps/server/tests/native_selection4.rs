use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
};
use dof100_server::{
    NativeCreation5Outcome, NativeCreation5Service, NativeSelection4Error, NativeSelection4Service,
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthRepository, MemoryNativeSelectionError as S, MemoryPinnedTutorialStart,
    SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::num::NonZeroU64;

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
fn move_role(
    repo: &MemoryNativeBirthRepository,
    id: CharacterId,
    revision: u64,
    item_index: usize,
) {
    let selected = repo
        .select_pinned_starter_role(realm(), PROFILE, owner(1), id, revision)
        .unwrap();
    let live = selected.role().live_starter();
    let row = live.instances()[item_index];
    repo.commit_pinned_starter_move(
        realm(),
        PROFILE,
        owner(1),
        &selected,
        StarterMoveRequest {
            scope: live.scope(),
            local_id: row.local_id,
            item: row.item,
            source: row.position,
            target: StarterMoveTarget::AutoBag,
        },
    )
    .unwrap();
}
fn level2(repo: &MemoryNativeBirthRepository, id: CharacterId) {
    let mut run = repo
        .start_pinned_tutorial(
            owner(1),
            MemoryPinnedTutorialStart {
                realm: realm(),
                profile_id: PROFILE.to_owned(),
                character: id,
                expected_role_revision: 0,
                run: NonZeroU64::MIN,
                dungeon: 7114,
            },
        )
        .unwrap();
    let first = run.route().rooms[0];
    run.observe_loaded(run.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = run
        .route()
        .rooms
        .iter()
        .find(|room| room.map == run.route().boss_map)
        .unwrap();
    run.observe_loaded(run.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    run.observe_settlement(run.scope(), boss.map, boss.enemies)
        .unwrap();
    let settled = repo
        .commit_pinned_tutorial(realm(), PROFILE, owner(1), &run)
        .unwrap();
    repo.commit_pinned_tutorial_level2(realm(), PROFILE, owner(1), &run, &settled)
        .unwrap();
    run.plan_memory_return(&settled).unwrap();
}

#[test]
fn actual_list_selects_display_index_and_live_role_only_as_read_only_pending_proof() {
    let repo = repo(Some(70));
    let first = birth(&repo, owner(1), b"First");
    let other = birth(&repo, owner(2), b"Other");
    let second = birth(&repo, owner(1), &[0x95, 0x32, 0x82, 0x36]);
    assert_eq!(second.get(), 102);
    level2(&repo, second);
    move_role(&repo, second, 2, 0);
    let c5 = NativeCreation5Service::new(&repo);
    let service = NativeSelection4Service::new(&repo);
    let host = c5
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let issued = service
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    assert_eq!(issued.roster().rows().len(), 2);
    assert_eq!(issued.roster().capacity(), 5);
    assert_eq!(issued.roster().rows()[1].level(), 2);
    assert_eq!(issued.roster().rows()[1].worn().len(), 5);
    let before = repo
        .load_pinned_role(realm(), PROFILE, owner(1), second)
        .unwrap();
    let before_other = repo
        .load_pinned_role(realm(), PROFILE, owner(2), other)
        .unwrap();
    let actual_account = repo
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    let pending = service
        .observe_pending_admission(owner(1), &issued, &[1, 0, 0xff, 0x99])
        .unwrap();
    assert_eq!(pending.roster_index(), 1);
    assert_eq!(pending.role(), &before);
    assert_eq!(pending.account(), &actual_account);
    assert!(pending.belongs_to(issued.list()));
    let another = service
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    assert!(!pending.belongs_to(another.list()));
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(1), second)
            .unwrap(),
        before
    );
    assert_eq!(
        repo.load_pinned_role(realm(), PROFILE, owner(2), other)
            .unwrap(),
        before_other
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        actual_account
    );
    assert_eq!(
        service
            .observe_pending_admission(owner(1), &issued, &[0, 0])
            .unwrap()
            .role()
            .identity()
            .id,
        first
    );
}

#[test]
fn malformed_foreign_wrong_channel_and_stale_whole_list_admissions_never_mutate() {
    let repo1 = repo(Some(70));
    let repo2 = repo(Some(70));
    let id = birth(&repo1, owner(1), b"First");
    let other_id = birth(&repo1, owner(1), b"Second");
    let c5 = NativeCreation5Service::new(&repo1);
    let service = NativeSelection4Service::new(&repo1);
    let host = c5
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service
            .issue_ordinary_character_list(owner(2), &host, 22)
            .err(),
        Some(NativeSelection4Error::WrongSelection)
    );
    assert_eq!(
        service
            .issue_ordinary_character_list(owner(1), &host, 113)
            .err(),
        Some(NativeSelection4Error::Storage(S::WrongChannel))
    );
    let issued = service
        .issue_ordinary_character_list(owner(1), &host, 22)
        .unwrap();
    assert_eq!(
        service
            .observe_pending_admission(owner(1), &issued, &[0])
            .err(),
        Some(NativeSelection4Error::InvalidRequest)
    );
    assert_eq!(
        service
            .observe_pending_admission(owner(1), &issued, &[100, 0])
            .err(),
        Some(NativeSelection4Error::Storage(S::IndexOutOfRange))
    );
    assert_eq!(
        service
            .observe_pending_admission(owner(2), &issued, &[0, 0])
            .err(),
        Some(NativeSelection4Error::Storage(S::WrongOwner))
    );
    assert_eq!(
        NativeSelection4Service::new(&repo2)
            .observe_pending_admission(owner(1), &issued, &[0, 0])
            .err(),
        Some(NativeSelection4Error::Storage(S::WrongRepository))
    );
    let first_before = repo1
        .load_pinned_role(realm(), PROFILE, owner(1), id)
        .unwrap();
    move_role(&repo1, other_id, 0, 0);
    // A non-selected roster member changed; old complete list is stale anyway.
    let current = repo1
        .observe_pinned_account(realm(), PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service
            .observe_pending_admission(owner(1), &issued, &[0, 0])
            .err(),
        Some(NativeSelection4Error::Storage(S::StaleList))
    );
    assert_eq!(
        service
            .issue_ordinary_character_list(owner(1), &host, 22)
            .err(),
        Some(NativeSelection4Error::StaleSelection)
    );
    assert_eq!(
        repo1
            .load_pinned_role(realm(), PROFILE, owner(1), id)
            .unwrap(),
        first_before
    );
    assert_eq!(
        repo1
            .observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        current
    );
}

#[test]
fn unknown_wallet_cannot_issue_ordinary_list_even_in_closed_realm() {
    let repo = repo(None);
    let c5 = NativeCreation5Service::new(&repo);
    let host = c5
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let service = NativeSelection4Service::new(&repo);
    assert_eq!(
        service
            .issue_ordinary_character_list(owner(1), &host, 22)
            .err(),
        Some(NativeSelection4Error::Storage(S::UnknownWallet))
    );
    assert_eq!(
        repo.observe_pinned_account(realm(), PROFILE, owner(1))
            .unwrap(),
        *host.account()
    );
}
