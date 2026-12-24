use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterError as R,
    NativeRosterRequest,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_birth_candidate::NativePinnedBirthCandidateError as C,
    native_pinned_roster::{NativePinnedRosterError as P, NativePinnedRosterRequest},
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError as E, MemoryNativeBirthRepository, MemoryStarterMoveError,
    MemoryTutorialError, MemoryTutorialStart, SyntheticBirthAccount, SyntheticBirthRealm,
    SyntheticCeraSeed,
};
use std::{
    num::NonZeroU64,
    sync::{Arc, Barrier},
    thread,
};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn wallet(amount: i32, revision: u64) -> Option<SyntheticCeraSeed> {
    Some(SyntheticCeraSeed { amount, revision })
}
fn genesis(amount: Option<SyntheticCeraSeed>, limit: i32, next: i32) -> SyntheticBirthRealm {
    SyntheticBirthRealm {
        realm: realm(1),
        world_revision: 8,
        next_id: next,
        configured_max: limit,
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
    MemoryNativeBirthRepository::new_pinned_synthetic(genesis(amount, 32, 100), PROFILE).unwrap()
}
fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}
fn request(
    store: &MemoryNativeBirthRepository,
    who: AccountId,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedRosterRequest {
    let current = store
        .observe_pinned_account(realm(1), PROFILE, who)
        .unwrap();
    NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: who,
        expected_world_revision: current.world_revision(),
        expected_account_revision: current.roster_revision(),
        name: name(raw),
        job,
        raw_branch: branch,
    }
}

#[test]
fn actual_cjk_non_bmp_births_inherit_wallet_and_commit_exact_live_ledgers() {
    for amount in [0, 1200, i32::MAX] {
        let store = repo(wallet(amount, 7));
        for (index, raw) in [CJK, NON_BMP].into_iter().enumerate() {
            let before = store
                .observe_pinned_account(realm(1), PROFILE, owner(1))
                .unwrap();
            let req = request(&store, owner(1), raw, 11, 4);
            let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
            assert_eq!(
                store
                    .observe_pinned_account(realm(1), PROFILE, owner(1))
                    .unwrap(),
                before
            );
            let receipt = store
                .commit_pinned_birth(owner(1), &candidate, before.wallet())
                .unwrap();
            let role = receipt.role();
            assert_eq!(role.identity(), candidate.allocation().member());
            assert_eq!(role.identity().name.raw(), raw);
            assert_eq!(role.identity().name.profile().id(), PROFILE);
            assert_eq!(role.identity().id, id(100 + index as u64));
            assert_eq!(usize::from(role.identity().slot), index);
            assert_eq!(role.revision(), 0);
            assert_eq!(role.birth_profile(), candidate.profile());
            assert_eq!(role.items(), candidate.items());
            assert_eq!(role.items().next_instance().get(), 7);
            assert_eq!(role.live_starter().scope().character, role.identity().id);
            assert_eq!(role.live_starter().scope().owner, owner(1));
            assert_eq!(role.live_starter().scope().revision, 0);
            assert!(!role.tutorial_finished());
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
            assert_eq!(observed.profile().id(), PROFILE);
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
                    .load_pinned_role(realm(1), PROFILE, owner(1), role.identity().id)
                    .unwrap(),
                *role
            );
            assert_eq!(
                store.load_pinned_role(realm(1), PROFILE, owner(2), role.identity().id),
                Err(E::RoleNotFound)
            );
            assert_eq!(
                &store
                    .observe_pinned_account(realm(1), PROFILE, owner(1))
                    .unwrap(),
                receipt.account()
            );
        }
        let other = store
            .observe_pinned_account(realm(1), PROFILE, owner(2))
            .unwrap();
        assert_eq!(other.roster_revision(), 20);
        assert_eq!(other.wallet().unwrap().amount(), 500);
        assert_eq!(other.wallet().unwrap().revision(), 1);
        assert!(other.roster().is_empty());
    }
}

#[test]
fn all_77_canonical_profiles_and_two_aliases_commit_in_pinned_mode() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut commits = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let store = repo(wallet(0, 0));
            let req = request(&store, owner(1), CJK, job as u8, branch);
            let cera = store
                .observe_pinned_account(realm(1), PROFILE, owner(1))
                .unwrap()
                .wallet();
            let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
            let receipt = store
                .commit_pinned_birth(owner(1), &candidate, cera)
                .unwrap();
            assert_eq!(receipt.role().birth_profile(), candidate.profile());
            assert_eq!(receipt.role().items(), candidate.items());
            assert_eq!(receipt.role().identity().name.raw(), CJK);
            skills += receipt.role().birth_profile().career().skills().len();
            commits += 1;
        }
    }
    assert_eq!((commits, skills), (77, 970));
    for job in [9, 10] {
        let store = repo(wallet(0, 0));
        let req = request(&store, owner(1), NON_BMP, job, 1);
        let cera = store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap()
            .wallet();
        let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
        let receipt = store
            .commit_pinned_birth(owner(1), &candidate, cera)
            .unwrap();
        assert_eq!(receipt.role().identity().birth_career.branch(), 0);
        assert_eq!(receipt.role().birth_profile().career().branch(), 0);
        assert_eq!(receipt.role().items().branch(), 0);
    }
}

#[test]
fn unknown_or_wrong_wallet_and_wrong_owner_do_not_publish_or_burn_id() {
    let unknown = repo(None);
    let before = unknown
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let req = request(&unknown, owner(1), CJK, 0, 0);
    let candidate = unknown.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    assert_eq!(
        unknown.commit_pinned_birth(owner(1), &candidate, None),
        Err(E::UnknownWallet)
    );
    assert_eq!(
        unknown
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert_eq!(
        unknown.load_pinned_role(realm(1), PROFILE, owner(1), id(100)),
        Err(E::RoleNotFound)
    );
    let other = req_for_known(&unknown);
    let wallet = unknown
        .observe_pinned_account(realm(1), PROFILE, owner(2))
        .unwrap()
        .wallet();
    assert_eq!(
        unknown
            .commit_pinned_birth(owner(2), &other, wallet)
            .unwrap()
            .role()
            .identity()
            .id,
        id(100)
    );

    let store = repo(wallet_seed());
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let candidate = store
        .plan_pinned_birth(owner(1), &request(&store, owner(1), CJK, 0, 0), NOW)
        .unwrap();
    let other = store
        .observe_pinned_account(realm(1), PROFILE, owner(2))
        .unwrap()
        .wallet();
    let stale = repo(Some(SyntheticCeraSeed {
        amount: 1000,
        revision: 6,
    }))
    .observe_pinned_account(realm(1), PROFILE, owner(1))
    .unwrap()
    .wallet();
    let altered = repo(Some(SyntheticCeraSeed {
        amount: 1001,
        revision: 7,
    }))
    .observe_pinned_account(realm(1), PROFILE, owner(1))
    .unwrap()
    .wallet();
    let mut other_realm = genesis(wallet_seed(), 32, 100);
    other_realm.realm = realm(2);
    let foreign = MemoryNativeBirthRepository::new_pinned_synthetic(other_realm, PROFILE)
        .unwrap()
        .observe_pinned_account(realm(2), PROFILE, owner(1))
        .unwrap()
        .wallet();
    for proof in [None, other, stale, altered, foreign] {
        assert_eq!(
            store.commit_pinned_birth(owner(1), &candidate, proof),
            Err(E::WalletMismatch)
        );
        assert_eq!(
            store
                .observe_pinned_account(realm(1), PROFILE, owner(1))
                .unwrap(),
            before
        );
        assert_eq!(
            store.load_pinned_role(realm(1), PROFILE, owner(1), id(100)),
            Err(E::RoleNotFound)
        );
    }
    assert_eq!(
        store.commit_pinned_birth(owner(2), &candidate, before.wallet()),
        Err(E::PinnedCandidate(C::Roster(P::Roster(R::WrongOwner))))
    );
    assert_eq!(
        store
            .commit_pinned_birth(owner(1), &candidate, before.wallet())
            .unwrap()
            .role()
            .identity()
            .id,
        id(100)
    );
}
fn wallet_seed() -> Option<SyntheticCeraSeed> {
    wallet(1000, 7)
}
fn req_for_known(
    store: &MemoryNativeBirthRepository,
) -> dof100_domain::native_pinned_birth_candidate::NativePinnedBirthCandidate {
    store
        .plan_pinned_birth(owner(2), &request(store, owner(2), NON_BMP, 0, 0), NOW)
        .unwrap()
}

#[test]
fn same_ordinal_key_concurrent_cross_account_birth_only_publishes_once() {
    for (one, two) in [
        (&[0xa3, 0xc1][..], &[0xa3, 0xe1][..]),
        (&[0xa6, 0xb2][..], &[0x81, 0x30, 0xcb, 0x39][..]),
    ] {
        let store = Arc::new(repo(wallet_seed()));
        let a = store
            .plan_pinned_birth(owner(1), &request(&store, owner(1), one, 0, 0), NOW)
            .unwrap();
        let b = store
            .plan_pinned_birth(owner(2), &request(&store, owner(2), two, 0, 0), NOW)
            .unwrap();
        let w1 = store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap()
            .wallet();
        let w2 = store
            .observe_pinned_account(realm(1), PROFILE, owner(2))
            .unwrap()
            .wallet();
        let barrier = Arc::new(Barrier::new(2));
        let results: Vec<_> = [(owner(1), a, w1), (owner(2), b, w2)]
            .into_iter()
            .map(|(caller, candidate, w)| {
                let store = Arc::clone(&store);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    store.commit_pinned_birth(caller, &candidate, w)
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| matches!(
                    r,
                    Err(E::PinnedCandidate(C::Roster(P::Roster(R::StaleVersion))))
                ))
                .count(),
            1
        );
        let r1 = store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap();
        let r2 = store
            .observe_pinned_account(realm(1), PROFILE, owner(2))
            .unwrap();
        assert_eq!(r1.roster().len() + r2.roster().len(), 1);
        assert_eq!(r1.world_revision(), 9);
        assert_eq!(r2.world_revision(), 9);
        assert_eq!(r1.wallet(), w1);
        assert_eq!(r2.wallet(), w2);
        let duplicate = request(&store, owner(2), two, 0, 0);
        assert_eq!(
            store.plan_pinned_birth(owner(2), &duplicate, NOW),
            Err(E::PinnedCandidate(C::Roster(P::Roster(R::NameTaken))))
        );
        let next = store
            .plan_pinned_birth(owner(2), &request(&store, owner(2), CJK, 0, 0), NOW)
            .unwrap();
        let receipt = store
            .commit_pinned_birth(owner(2), &next, r2.wallet())
            .unwrap();
        assert_eq!(receipt.role().identity().id, id(101));
    }
}

#[test]
fn wrong_mode_rejects_legacy_api_and_mutation_routes_on_pinned_instance() {
    let pinned = repo(wallet_seed());
    let ascii =
        MemoryNativeBirthRepository::new_synthetic(genesis(wallet_seed(), 32, 100)).unwrap();
    let old_req = NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: 8,
        expected_account_revision: 10,
        name: NativeAsciiRoleName::new(b"Ascii").unwrap(),
        job: 0,
        raw_branch: 0,
    };
    let old = ascii.plan_birth(owner(1), &old_req, NOW).unwrap();
    let old_wallet = ascii.observe_account(realm(1), owner(1)).unwrap().wallet();
    let req = request(&pinned, owner(1), CJK, 0, 0);
    let before = pinned
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let fresh = pinned.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    assert_eq!(
        pinned.observe_account(realm(1), owner(1)),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        pinned.plan_birth(owner(1), &old_req, NOW),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        pinned.commit_birth(owner(1), &old, old_wallet),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        pinned.load_role(realm(1), owner(1), id(100)),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        ascii.observe_pinned_account(realm(1), PROFILE, owner(1)),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        ascii.plan_pinned_birth(owner(1), &req, NOW),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        ascii.commit_pinned_birth(owner(1), &fresh, before.wallet()),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        ascii.load_pinned_role(realm(1), PROFILE, owner(1), id(100)),
        Err(E::WrongNameMode)
    );
    assert_eq!(
        pinned
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    let actual = pinned
        .commit_pinned_birth(owner(1), &fresh, before.wallet())
        .unwrap();
    assert!(matches!(
        pinned.select_starter_role(realm(1), owner(1), id(100), 0),
        Err(MemoryStarterMoveError::Store(E::WrongNameMode))
    ));
    assert!(matches!(
        pinned.start_tutorial(
            owner(1),
            MemoryTutorialStart {
                realm: realm(1),
                character: id(100),
                expected_role_revision: 0,
                run: NonZeroU64::new(1).unwrap(),
                dungeon: 1,
            }
        ),
        Err(MemoryTutorialError::Store(E::WrongNameMode))
    ));
    assert_eq!(
        pinned
            .load_pinned_role(realm(1), PROFILE, owner(1), id(100))
            .unwrap(),
        *actual.role()
    );
    assert_eq!(
        &pinned
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        actual.account()
    );
    // ASCII fixture is independently unchanged and still can publish with its old API.
    assert_eq!(
        ascii
            .commit_birth(owner(1), &old, old_wallet)
            .unwrap()
            .role()
            .identity()
            .id,
        id(100)
    );
}

#[test]
fn profile_genesis_and_allocation_boundaries() {
    assert!(matches!(
        MemoryNativeBirthRepository::new_pinned_synthetic(
            genesis(wallet_seed(), 32, 100),
            "windows-nls"
        ),
        Err(E::PinnedProfile(NativeEncodedNameError::UnsupportedProfile))
    ));
    assert!(matches!(
        MemoryNativeBirthRepository::new_pinned_synthetic(genesis(wallet(-1, 7), 32, 100), PROFILE),
        Err(E::InvalidGenesis)
    ));
    let mut duplicate = genesis(wallet_seed(), 32, 100);
    duplicate.accounts.push(duplicate.accounts[0]);
    assert!(matches!(
        MemoryNativeBirthRepository::new_pinned_synthetic(duplicate, PROFILE),
        Err(E::InvalidGenesis)
    ));
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(
        genesis(wallet_seed(), 1, 65535),
        PROFILE,
    )
    .unwrap();
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let mut req = request(&store, owner(1), CJK, 0, 0);
    req.profile_id = "unknown".to_owned();
    assert_eq!(
        store.plan_pinned_birth(owner(1), &req, NOW),
        Err(E::PinnedProfile(NativeEncodedNameError::UnsupportedProfile))
    );
    req.profile_id = PROFILE.to_owned();
    req.expected_account_revision = 9;
    assert_eq!(
        store.plan_pinned_birth(owner(1), &req, NOW),
        Err(E::PinnedCandidate(C::Roster(P::Roster(R::StaleVersion))))
    );
    req.expected_account_revision = 10;
    let last = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    let receipt = store
        .commit_pinned_birth(owner(1), &last, before.wallet())
        .unwrap();
    assert_eq!(receipt.role().identity().id, id(65535));
    assert_eq!(receipt.next_id(), 65536);
    assert_eq!(
        store.commit_pinned_birth(owner(1), &last, before.wallet()),
        Err(E::PinnedCandidate(C::Roster(P::Roster(R::StaleVersion))))
    );
    let full = request(&store, owner(1), NON_BMP, 0, 0);
    assert_eq!(
        store.plan_pinned_birth(owner(1), &full, NOW),
        Err(E::PinnedCandidate(C::Roster(P::Roster(R::RosterFull))))
    );
    let exhausted = request(&store, owner(2), NON_BMP, 0, 0);
    assert_eq!(
        store.plan_pinned_birth(owner(2), &exhausted, NOW),
        Err(E::PinnedCandidate(C::Roster(P::Roster(R::IdExhausted))))
    );
    assert_eq!(
        store.load_pinned_role(realm(1), "unknown", owner(1), id(65535)),
        Err(E::PinnedProfile(NativeEncodedNameError::UnsupportedProfile))
    );
    assert_eq!(
        store.load_pinned_role(realm(2), PROFILE, owner(1), id(65535)),
        Err(E::WrongRealm)
    );
    let mut overflow = genesis(wallet_seed(), 32, 100);
    overflow.world_revision = u64::MAX;
    let overflow = MemoryNativeBirthRepository::new_pinned_synthetic(overflow, PROFILE).unwrap();
    let req = request(&overflow, owner(1), CJK, 0, 0);
    assert_eq!(
        overflow.plan_pinned_birth(owner(1), &req, NOW),
        Err(E::PinnedCandidate(C::Roster(P::Roster(
            R::RevisionOverflow
        ))))
    );
}
