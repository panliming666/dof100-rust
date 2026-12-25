use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_shared_materials::{SharedMaterialKind, SharedMaterialScope},
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError as E, MemoryNativeBirthRepository, PinnedFreshRoleDeletionRequest,
    SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}

fn genesis() -> SyntheticBirthRealm {
    SyntheticBirthRealm {
        realm: realm(1),
        world_revision: 8,
        next_id: 100,
        configured_max: 50,
        accounts: vec![
            SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 10,
                wallet: Some(SyntheticCeraSeed {
                    amount: 123,
                    revision: 4,
                }),
            },
            SyntheticBirthAccount {
                owner: owner(2),
                roster_revision: 20,
                wallet: Some(SyntheticCeraSeed {
                    amount: 456,
                    revision: 8,
                }),
            },
        ],
    }
}

fn repo() -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(genesis(), PROFILE).unwrap()
}

fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}

fn birth(store: &MemoryNativeBirthRepository, who: AccountId, raw: &[u8]) -> CharacterId {
    let account = store
        .observe_pinned_account(realm(1), PROFILE, who)
        .unwrap();
    let request = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: who,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: name(raw),
        job: 0,
        raw_branch: 0,
    };
    let candidate = store.plan_pinned_birth(who, &request, 1766613600).unwrap();
    store
        .commit_pinned_birth(who, &candidate, account.wallet())
        .unwrap()
        .role()
        .identity()
        .id
}

#[test]
fn genuine_fresh_accounts_have_complete_independent_zero_pools_before_any_birth() {
    let store = repo();
    for who in [owner(1), owner(2)] {
        let account = store
            .observe_pinned_account(realm(1), PROFILE, who)
            .unwrap();
        let materials = store
            .observe_pinned_account_materials(realm(1), PROFILE, who)
            .unwrap();
        assert_eq!(
            materials.scope(),
            SharedMaterialScope {
                realm: realm(1),
                owner: who,
                revision: 0,
            }
        );
        assert_eq!(
            materials.rows().map(|row| (row.item, row.quantity)),
            SharedMaterialKind::ALL.map(|kind| (kind.item(), 0))
        );
        assert!(account.roster().is_empty());
        assert_eq!(
            store
                .observe_pinned_account(realm(1), PROFILE, who)
                .unwrap(),
            account
        );
    }
    assert_eq!(
        store.observe_pinned_account_materials(realm(1), PROFILE, owner(3)),
        Err(E::UnknownAccount)
    );
    assert_eq!(
        store.observe_pinned_account_materials(realm(2), PROFILE, owner(1)),
        Err(E::WrongRealm)
    );
    assert!(
        store
            .observe_pinned_account_materials(realm(1), "unsupported", owner(1))
            .is_err()
    );
    let ascii = MemoryNativeBirthRepository::new_synthetic(genesis()).unwrap();
    assert_eq!(
        ascii.observe_pinned_account_materials(realm(1), PROFILE, owner(1)),
        Err(E::WrongNameMode)
    );
}

#[test]
fn actual_births_share_the_account_scope_without_adding_role_balances() {
    let store = repo();
    let pool = store
        .observe_pinned_account_materials(realm(1), PROFILE, owner(1))
        .unwrap();
    let foreign_pool = store
        .observe_pinned_account_materials(realm(1), PROFILE, owner(2))
        .unwrap();
    let a = birth(&store, owner(1), b"First");
    let b = birth(&store, owner(1), b"Second");
    let foreign = birth(&store, owner(2), b"Other");
    for (who, id, expected) in [
        (owner(1), a, &pool),
        (owner(1), b, &pool),
        (owner(2), foreign, &foreign_pool),
    ] {
        let role = store.load_pinned_role(realm(1), PROFILE, who, id).unwrap();
        let account = store
            .observe_pinned_account(realm(1), PROFILE, who)
            .unwrap();
        let observed = store
            .observe_pinned_role_materials(realm(1), PROFILE, who, id)
            .unwrap();
        assert_eq!(observed.role(), id);
        assert_eq!(observed.role_revision(), role.revision());
        assert_eq!(observed.balances(), expected);
        assert_eq!(
            store.load_pinned_role(realm(1), PROFILE, who, id).unwrap(),
            role
        );
        assert_eq!(
            store
                .observe_pinned_account(realm(1), PROFILE, who)
                .unwrap(),
            account
        );
        assert_eq!(
            account.wallet().unwrap().amount(),
            if who == owner(1) { 123 } else { 456 }
        );
        assert_eq!(
            account.wallet().unwrap().revision(),
            if who == owner(1) { 4 } else { 8 }
        );
    }
    assert_eq!(
        store.observe_pinned_role_materials(realm(1), PROFILE, owner(1), foreign),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.observe_pinned_role_materials(realm(1), PROFILE, owner(2), a),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.observe_pinned_role_materials(realm(1), PROFILE, owner(3), a),
        Err(E::UnknownAccount)
    );
}

#[test]
fn real_last_role_deletion_and_rebirth_keep_the_account_value_and_wallet() {
    let store = repo();
    let id = birth(&store, owner(1), b"First");
    let account = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let role = store
        .load_pinned_role(realm(1), PROFILE, owner(1), id)
        .unwrap();
    let before = store
        .observe_pinned_account_materials(realm(1), PROFILE, owner(1))
        .unwrap();
    let request = PinnedFreshRoleDeletionRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        character: id,
        exact_name: name(b"First"),
        expected_world_revision: account.world_revision(),
        expected_roster_revision: account.roster_revision(),
        expected_role_revision: role.revision(),
    };
    let selected = store
        .select_pinned_fresh_deletion(owner(1), &request)
        .unwrap();
    store
        .commit_pinned_fresh_deletion(realm(1), PROFILE, owner(1), &selected)
        .unwrap();
    let empty = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    assert!(empty.roster().is_empty());
    assert_eq!(empty.wallet(), account.wallet());
    assert_eq!(
        store
            .observe_pinned_account_materials(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert_eq!(
        store.observe_pinned_role_materials(realm(1), PROFILE, owner(1), id),
        Err(E::RoleNotFound)
    );
    let new_id = birth(&store, owner(1), b"First");
    assert_ne!(new_id, id);
    let new_account = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    assert_eq!(new_account.wallet(), account.wallet());
    assert_eq!(new_account.roster()[0].slot, 0);
    assert_eq!(
        store
            .observe_pinned_role_materials(realm(1), PROFILE, owner(1), new_id)
            .unwrap()
            .balances(),
        &before
    );
}
