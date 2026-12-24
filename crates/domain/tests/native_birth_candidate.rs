use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRealmRosterView, NativeRosterAccount, NativeRosterCompleteness, NativeRosterError,
    NativeRosterMember, NativeRosterObservation, NativeRosterRequest,
    native_birth_candidate::{
        NativeBirthCandidateError as E, NativeBirthCommitBlocker, plan_native_birth_candidate,
    },
    native_birth_item_ledger::{BirthEquipmentPosition, NativeBirthItemLedger},
    native_fresh_role::{FreshRoleProfileError, plan_native_fresh_role},
};
use std::num::NonZeroU64;

const SAMPLE: i64 = 1766613600;
const COUNT: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];

fn realm(value: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(value).unwrap())
}
fn owner(value: u64) -> AccountId {
    AccountId::new(value).unwrap()
}
fn name(raw: &[u8]) -> NativeAsciiRoleName {
    NativeAsciiRoleName::new(raw).unwrap()
}

fn view(world: u64, account_revision: u64, highwater: i32, occupied: u8) -> NativeRealmRosterView {
    NativeRealmRosterView::new_trusted(NativeRosterObservation {
        completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
        realm: realm(1),
        world_revision: world,
        next_id: highwater,
        configured_max: 32,
        accounts: vec![
            NativeRosterAccount {
                owner: owner(1),
                revision: account_revision,
            },
            NativeRosterAccount {
                owner: owner(2),
                revision: 1,
            },
        ],
        members: vec![
            NativeRosterMember {
                realm: realm(1),
                owner: owner(1),
                id: CharacterId::new(10).unwrap(),
                slot: occupied,
                name: name(b"Existing"),
                birth_career: NativeBirthCareer::from_raw_creation(0, 0).unwrap(),
            },
            NativeRosterMember {
                realm: realm(1),
                owner: owner(2),
                id: CharacterId::new(99).unwrap(),
                slot: 0,
                name: name(b"Other"),
                birth_career: NativeBirthCareer::from_raw_creation(1, 0).unwrap(),
            },
        ],
    })
    .unwrap()
}

fn request(job: u8, raw_branch: u8) -> NativeRosterRequest {
    NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: 8,
        expected_account_revision: 10,
        name: name(b"Fresh"),
        job,
        raw_branch,
    }
}

#[test]
fn all_original_careers_bind_identity_profile_and_local_items_once() {
    let world = view(8, 10, 100, 0);
    let mut count = 0;
    let mut total_skill_rows = 0;
    for (job, len) in COUNT.into_iter().enumerate() {
        let job = job as u8;
        for branch in 0..len {
            let req = request(job, branch);
            let candidate = plan_native_birth_candidate(&world, owner(1), &req, SAMPLE).unwrap();
            let alloc = candidate.allocation();
            let member = alloc.member();
            assert_eq!(
                (member.realm, member.owner, member.id.get(), member.slot),
                (realm(1), owner(1), 100, 1)
            );
            assert_eq!(
                (member.birth_career.job(), member.birth_career.branch()),
                (job, branch)
            );
            assert_eq!(member.name, req.name);
            assert_eq!(alloc.ordered_account_roster().len(), 2);
            assert_eq!(alloc.roster_index(), 1);
            assert_eq!(
                (
                    alloc.proposed_next_id(),
                    alloc.proposed_world_revision(),
                    alloc.proposed_account_revision()
                ),
                (101, 9, 11)
            );
            let expected = plan_native_fresh_role(job, branch, SAMPLE).unwrap();
            assert_eq!(candidate.profile(), &expected);
            let ledger = candidate.items();
            assert_eq!(
                ledger,
                &NativeBirthItemLedger::from_starter(expected.starter_equipment()).unwrap()
            );
            assert_eq!(ledger.next_instance().get(), 7);
            assert_eq!(
                ledger.instances().map(|row| row.local_id.get()),
                [1, 2, 3, 4, 5, 6]
            );
            assert!(ledger.instances().iter().all(|row| matches!(
                row.position,
                BirthEquipmentPosition::Worn(_)
            ) && row.quantity == 1));
            assert_eq!(ledger.carried_equipment().count(), 0);
            assert!(ledger.material_counts().is_empty());
            assert!(candidate.profile().raw_accepted_quests().is_empty());
            assert!(candidate.profile().raw_completed_quests().is_empty());
            assert_eq!(
                candidate.commit_blocker(),
                NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
            );
            assert_eq!(candidate.revalidate(&world, owner(1), &req), Ok(()));
            count += 1;
            total_skill_rows += candidate.profile().career().skills().len();
        }
    }
    assert_eq!((count, total_skill_rows), (77, 970));
    assert_eq!(
        world
            .observe_account_roster(realm(1), owner(1))
            .unwrap()
            .len(),
        1
    );
    assert!(
        world
            .observe_name_available(realm(1), owner(1), &name(b"Fresh"))
            .unwrap()
    );
}

#[test]
fn original_alias_creates_same_profile_and_items_but_binds_exact_request() {
    let world = view(8, 10, 100, 0);
    for job in [9, 10] {
        let alias = request(job, 1);
        let canonical = request(job, 0);
        let a = plan_native_birth_candidate(&world, owner(1), &alias, SAMPLE).unwrap();
        let b = plan_native_birth_candidate(&world, owner(1), &canonical, SAMPLE).unwrap();
        assert_eq!(a.allocation(), b.allocation());
        assert_eq!(a.profile(), b.profile());
        assert_eq!(a.items(), b.items());
        assert_eq!(
            a.revalidate(&world, owner(1), &canonical),
            Err(E::RequestMismatch)
        );
    }
}

#[test]
fn request_and_caller_scope_mismatches_fail_without_reservation() {
    let world = view(8, 10, 100, 0);
    let req = request(0, 1);
    let candidate = plan_native_birth_candidate(&world, owner(1), &req, SAMPLE).unwrap();
    assert_eq!(
        candidate.revalidate(&world, owner(2), &req),
        Err(E::Roster(NativeRosterError::WrongOwner))
    );
    assert_eq!(
        plan_native_birth_candidate(&world, owner(2), &req, SAMPLE),
        Err(E::Roster(NativeRosterError::WrongOwner))
    );
    let mut wrong = req.clone();
    wrong.realm = realm(2);
    assert_eq!(
        plan_native_birth_candidate(&world, owner(1), &wrong, SAMPLE),
        Err(E::Roster(NativeRosterError::WrongRealm))
    );
    assert_eq!(
        candidate.revalidate(&world, owner(1), &wrong),
        Err(E::RequestMismatch)
    );
    wrong = req.clone();
    wrong.name = name(b"fRESH");
    assert_eq!(
        candidate.revalidate(&world, owner(1), &wrong),
        Err(E::RequestMismatch)
    );
    wrong = req.clone();
    wrong.raw_branch = 2;
    assert_eq!(
        candidate.revalidate(&world, owner(1), &wrong),
        Err(E::RequestMismatch)
    );
    wrong = req.clone();
    wrong.name = name(b"oTHER");
    assert_eq!(
        plan_native_birth_candidate(&world, owner(1), &wrong, SAMPLE),
        Err(E::Roster(NativeRosterError::NameTaken))
    );
    wrong = req.clone();
    wrong.owner = owner(3);
    assert_eq!(
        plan_native_birth_candidate(&world, owner(3), &wrong, SAMPLE),
        Err(E::Roster(NativeRosterError::UnknownAccount))
    );
    assert!(
        world
            .observe_name_available(realm(1), owner(1), &req.name)
            .unwrap()
    );
}

#[test]
fn revalidation_rejects_stale_versions_or_changed_id_and_slot() {
    let req = request(11, 4);
    let before = view(8, 10, 100, 0);
    let candidate = plan_native_birth_candidate(&before, owner(1), &req, SAMPLE).unwrap();
    for current in [view(9, 10, 100, 0), view(8, 11, 100, 0)] {
        assert_eq!(
            candidate.revalidate(&current, owner(1), &req),
            Err(E::Roster(NativeRosterError::StaleVersion))
        );
    }
    // Even a synthetic stale observation with the same version number
    // cannot substitute a different ID or first-free slot.
    for current in [view(8, 10, 101, 0), view(8, 10, 100, 1)] {
        assert_eq!(
            candidate.revalidate(&current, owner(1), &req),
            Err(E::AllocationChanged)
        );
    }
    assert_eq!(candidate.revalidate(&before, owner(1), &req), Ok(()));
}

#[test]
fn invalid_profile_or_identity_cannot_be_a_partial_birth() {
    let world = view(8, 10, 100, 0);
    let req = request(0, 0);
    assert_eq!(
        plan_native_birth_candidate(&world, owner(1), &req, -1),
        Err(E::Profile(FreshRoleProfileError::InvalidCreationTime))
    );
    assert_eq!(
        plan_native_birth_candidate(&world, owner(1), &request(0, 16), SAMPLE),
        Err(E::Roster(NativeRosterError::UnsupportedCareer))
    );
    let exhausted = view(8, 10, 65536, 0);
    assert_eq!(
        plan_native_birth_candidate(&exhausted, owner(1), &req, SAMPLE),
        Err(E::Roster(NativeRosterError::IdExhausted))
    );
    assert_eq!(
        world
            .observe_account_roster(realm(1), owner(1))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn pure_candidate_neither_creates_nor_updates_any_legacy_role() {
    let world = view(8, 10, 100, 0);
    let mut existing =
        dof100_domain::Character::new(CharacterId::new(10).unwrap(), owner(1), "Existing".into())
            .unwrap();
    existing.credit_gold(120).unwrap();
    let before = existing.clone();
    let req = request(11, 4);
    let candidate = plan_native_birth_candidate(&world, owner(1), &req, SAMPLE).unwrap();
    assert_eq!(candidate.clone(), candidate);
    assert_eq!(
        candidate.commit_blocker(),
        NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
    );
    assert_eq!(existing, before);
    assert_eq!(existing.gold(), 120);
    assert!(existing.native_bag().is_none());
    assert!(existing.native_wear().is_none());
    assert!(existing.native_faction().is_none());
    assert!(existing.fatigue().is_none());
}
