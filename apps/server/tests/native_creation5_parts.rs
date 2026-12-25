use dof100_domain::{
    AccountId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
};
use dof100_server::{
    NativeCreation5PreparationError, NativeCreation5ReceiptFacts, NativeCreation5RequestScope,
    NativeCreation5WalletFacts, parse_native_creation5_request, project_native_creation5_parts,
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;

#[test]
fn pure_shared_shapes_check_sealed_receipt_facts_and_reject_inconsistent_projections() {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    let repo = MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm,
            world_revision: 5,
            next_id: 10,
            configured_max: 5,
            accounts: vec![SyntheticBirthAccount {
                owner,
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 400,
                    revision: 8,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap();
    let before = repo.observe_pinned_account(realm, PROFILE, owner).unwrap();
    let scope = NativeCreation5RequestScope {
        realm,
        owner,
        profile: before.profile(),
        world_revision: before.world_revision(),
        roster_revision: before.roster_revision(),
    };
    let wallet = NativeCreation5WalletFacts {
        realm,
        owner,
        profile: before.profile(),
        amount: 400,
        revision: 8,
    };
    assert_eq!(
        parse_native_creation5_request(scope, &[0]),
        Err(NativeCreation5PreparationError::Rejected20)
    );
    let body = [
        9, 4, 0, 0, 0, 0x95, 0x32, 0x82, 0x36, 0, 0, 255, 0, 1, 0, 0, 0,
    ];
    let request = parse_native_creation5_request(scope, &body).unwrap();
    assert_eq!(request.raw_branch, 1);
    let candidate = repo.plan_pinned_birth(owner, &request, 1766613600).unwrap();
    let receipt = repo
        .commit_pinned_birth(owner, &candidate, before.wallet())
        .unwrap();
    let facts = || NativeCreation5ReceiptFacts {
        scope: NativeCreation5RequestScope {
            realm,
            owner,
            profile: before.profile(),
            world_revision: receipt.account().world_revision(),
            roster_revision: receipt.account().roster_revision(),
        },
        wallet: Some(wallet),
        role_identity: receipt.role().identity(),
        role_revision: receipt.role().revision(),
        role_profile: receipt.role().birth_profile(),
        role_items: receipt.role().items(),
        roster_index: receipt.roster_index(),
        next_id: receipt.next_id(),
        roster: receipt.account().roster(),
        live_roster: receipt.live_roster(),
    };
    let parts = project_native_creation5_parts(&candidate, wallet, facts()).unwrap();
    assert_eq!(
        parts.ack().encode(),
        [1, 0, 0, 4, 0, 0, 0, 0x95, 0x32, 0x82, 0x36]
    );
    assert_eq!(parts.roster().capacity(), 5);
    assert_eq!(parts.roster().rows()[0].grow(), 0);
    let mut stale = facts();
    stale.scope.world_revision -= 1;
    assert!(project_native_creation5_parts(&candidate, wallet, stale).is_err());
    let mut wrong_wallet = facts();
    wrong_wallet.wallet = Some(NativeCreation5WalletFacts {
        amount: 401,
        ..wallet
    });
    assert!(project_native_creation5_parts(&candidate, wallet, wrong_wallet).is_err());
    let mut wrong_index = facts();
    wrong_index.roster_index = 1;
    assert!(project_native_creation5_parts(&candidate, wallet, wrong_index).is_err());
    let mut incomplete = facts();
    let mut snapshot = receipt.live_roster().clone();
    snapshot.rows[0].worn.clear();
    incomplete.live_roster = &snapshot;
    assert!(project_native_creation5_parts(&candidate, wallet, incomplete).is_err());
    let mut incomplete = facts();
    incomplete.roster = &[];
    assert!(project_native_creation5_parts(&candidate, wallet, incomplete).is_err());
    // Pure projection neither authorizes nor mutates actual storage.
    assert_eq!(
        repo.observe_pinned_account(realm, PROFILE, owner).unwrap(),
        *receipt.account()
    );
}
