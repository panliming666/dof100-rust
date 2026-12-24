use dof100_domain::{
    AccountId, CharacterId, FatigueDay, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRealmRosterView, NativeRosterAccount, NativeRosterCompleteness, NativeRosterError as R,
    NativeRosterObservation, NativeRosterRequest,
    native_birth_candidate::{NativeBirthCommitBlocker, plan_native_birth_candidate},
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_fresh_role::FreshRoleProfileError,
    native_pinned_birth_candidate::{
        NativePinnedBirthCandidateError as E, plan_native_pinned_birth_candidate,
    },
    native_pinned_roster::{
        NativePinnedRosterCompleteness, NativePinnedRosterError as P, NativePinnedRosterMember,
        NativePinnedRosterObservation, NativePinnedRosterRequest, NativePinnedRosterView,
    },
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const CLOCK: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const CJK_OTHER: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xd2, 0xd2];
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
fn name(bytes: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), bytes).unwrap()
}
fn accounts() -> Vec<NativeRosterAccount> {
    vec![
        NativeRosterAccount {
            owner: owner(1),
            revision: 10,
        },
        NativeRosterAccount {
            owner: owner(2),
            revision: 20,
        },
    ]
}
fn member(account: u64, identifier: u64, slot: u8, raw: &[u8]) -> NativePinnedRosterMember {
    NativePinnedRosterMember {
        realm: realm(1),
        owner: owner(account),
        id: id(identifier),
        slot,
        name: name(raw),
        birth_career: NativeBirthCareer::from_raw_creation(0, 0).unwrap(),
    }
}
fn observation(next: i32, members: Vec<NativePinnedRosterMember>) -> NativePinnedRosterObservation {
    NativePinnedRosterObservation {
        completeness: NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm,
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        world_revision: 8,
        next_id: next,
        configured_max: 50,
        accounts: accounts(),
        members,
    }
}
fn view(next: i32, members: Vec<NativePinnedRosterMember>) -> NativePinnedRosterView {
    NativePinnedRosterView::new_trusted(observation(next, members)).unwrap()
}
fn request(account: u64, raw: &[u8], job: u8, raw_branch: u8) -> NativePinnedRosterRequest {
    NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: owner(account),
        expected_world_revision: 8,
        expected_account_revision: account * 10,
        name: name(raw),
        job,
        raw_branch,
    }
}

#[test]
fn cjk_and_non_bmp_birth_identity_are_exact_and_uncommitted() {
    let view = view(
        1,
        vec![member(2, 49, 0, CJK_OTHER), member(1, 9, 3, b"Old")],
    );
    let before = view.clone();
    for (raw, decoded) in [(CJK, "角色甲"), (NON_BMP, "\u{20000}")] {
        let req = request(1, raw, 0, 1);
        let b = plan_native_pinned_birth_candidate(&view, owner(1), &req, CLOCK).unwrap();
        assert_eq!(b.request(), &req);
        assert_eq!(b.allocation().member().name.raw(), raw);
        assert_eq!(b.allocation().member().name.decoded(), decoded);
        assert_eq!(b.allocation().member().name.profile().id(), PROFILE);
        assert_eq!(b.allocation().member().owner, owner(1));
        assert_eq!(b.allocation().member().id, id(50));
        assert_eq!(b.allocation().member().slot, 0);
        assert_eq!(b.allocation().roster_index(), 0);
        assert_eq!(b.allocation().proposed_next_id(), 51);
        assert_eq!(b.allocation().proposed_world_revision(), 9);
        assert_eq!(b.allocation().proposed_account_revision(), 11);
        assert_eq!(b.profile().created_utc_seconds(), CLOCK);
        assert_eq!(
            b.profile().fatigue_day(),
            FatigueDay::from_unix_seconds(CLOCK)
        );
        assert_eq!(b.profile().location().town(), 38);
        assert_eq!(b.profile().location().area(), 0);
        assert_eq!(b.profile().location().x(), 1677);
        assert_eq!(b.profile().location().y(), 222);
        assert_eq!(b.profile().gold(), 0);
        assert_eq!(b.profile().fatigue_limit(), 156);
        assert_eq!(b.profile().fatigue_remaining(), 156);
        assert_eq!(b.profile().progression().level(), 1);
        assert_eq!(b.profile().progression().total_exp(), 0);
        assert_eq!(b.profile().sp_spent(), 0);
        assert!(!b.profile().tutorial_finished());
        assert!(b.profile().raw_accepted_quests().is_empty());
        assert!(b.profile().raw_completed_quests().is_empty());
        assert!(b.profile().raw_inventory().is_empty());
        assert!(b.profile().raw_avatar_inventory().is_empty());
        assert_eq!(b.profile().inventory_expansion_stage(), 0);
        assert_eq!(b.profile().personal_cargo_expansion_stage(), 0);
        assert_eq!(b.profile().personal_cargo_capacity(), 8);
        assert_eq!(b.items().instances().len(), 6);
        assert_eq!(b.items().next_instance().get(), 7);
        assert_eq!(
            b.commit_blocker(),
            NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
        );
        assert_eq!(b.revalidate(&view, owner(1), &req), Ok(()));
        assert!(
            view.observe_name_available(realm(1), PROFILE, owner(1), &req.name)
                .unwrap()
        );
        assert_eq!(view, before);
    }
}

#[test]
fn exact_77_canonical_careers_and_two_aliases_match_complete_ascii_profile_and_ledger() {
    let pinned = view(1, vec![]);
    let ascii = NativeRealmRosterView::new_trusted(NativeRosterObservation {
        completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
        realm: realm(1),
        world_revision: 8,
        next_id: 1,
        configured_max: 50,
        accounts: accounts(),
        members: vec![],
    })
    .unwrap();
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut canonical = 0;
    let mut aliases = 0;
    for job in 0..=15u8 {
        for branch in 0..=5u8 {
            let req = request(1, CJK, job, branch);
            let result = plan_native_pinned_birth_candidate(&pinned, owner(1), &req, CLOCK);
            let legal = branch < counts[usize::from(job)];
            let alias = matches!(job, 9 | 10) && branch == 1;
            if !(legal || alias) {
                assert_eq!(result, Err(E::Roster(P::Roster(R::UnsupportedCareer))));
                continue;
            }
            if legal {
                canonical += 1;
            }
            if alias {
                aliases += 1;
            }
            let actual = result.unwrap();
            let old = plan_native_birth_candidate(
                &ascii,
                owner(1),
                &NativeRosterRequest {
                    realm: realm(1),
                    owner: owner(1),
                    expected_world_revision: 8,
                    expected_account_revision: 10,
                    name: NativeAsciiRoleName::new(b"Role").unwrap(),
                    job,
                    raw_branch: branch,
                },
                CLOCK,
            )
            .unwrap();
            assert_eq!(actual.profile(), old.profile());
            assert_eq!(actual.items(), old.items());
            assert_eq!(
                actual.allocation().member().birth_career,
                old.allocation().member().birth_career
            );
            assert_eq!(actual.request().raw_branch, branch);
            assert_eq!(
                actual.allocation().member().birth_career.branch(),
                if alias { 0 } else { branch }
            );
            assert_eq!(
                actual.commit_blocker(),
                NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
            );
            assert_eq!(actual.revalidate(&pinned, owner(1), &req), Ok(()));
        }
    }
    assert_eq!((canonical, aliases), (77, 2));
}

#[test]
fn ordinal_name_taken_and_raw_case_request_replacement_are_distinct() {
    let upper = [0xa3, 0xc1];
    let lower = [0xa3, 0xe1];
    let occupied = view(1, vec![member(2, 5, 0, &upper)]);
    assert_eq!(
        plan_native_pinned_birth_candidate(&occupied, owner(1), &request(1, &lower, 0, 0), CLOCK),
        Err(E::Roster(P::Roster(R::NameTaken)))
    );
    let empty = view(1, vec![]);
    let req = request(1, &upper, 0, 0);
    let candidate = plan_native_pinned_birth_candidate(&empty, owner(1), &req, CLOCK).unwrap();
    let changed = request(1, &lower, 0, 0);
    assert!(req.name.ordinal_ignore_case_eq(&changed.name));
    assert_eq!(
        candidate.revalidate(&empty, owner(1), &changed),
        Err(E::Roster(P::RequestMismatch))
    );
    let different_career = request(1, &upper, 0, 1);
    assert_eq!(
        candidate.revalidate(&empty, owner(1), &different_career),
        Err(E::Roster(P::RequestMismatch))
    );
    let competing =
        plan_native_pinned_birth_candidate(&empty, owner(2), &request(2, &lower, 0, 0), CLOCK)
            .unwrap();
    assert_eq!(
        candidate.allocation().member().id,
        competing.allocation().member().id
    );
    assert!(
        empty
            .observe_name_available(realm(1), PROFILE, owner(1), &req.name)
            .unwrap()
    );
}

#[test]
fn current_recheck_rejects_realm_owner_profile_version_slot_id_or_overflow() {
    let old = view(1, vec![]);
    let req = request(1, CJK, 0, 0);
    let candidate = plan_native_pinned_birth_candidate(&old, owner(1), &req, CLOCK).unwrap();
    assert_eq!(
        candidate.revalidate(&old, owner(2), &req),
        Err(E::Roster(P::Roster(R::WrongOwner)))
    );
    let changed_id = view(2, vec![]);
    assert_eq!(
        candidate.revalidate(&changed_id, owner(1), &req),
        Err(E::Roster(P::AllocationChanged))
    );
    let changed_slot = view(1, vec![member(1, 4, 0, b"New")]);
    assert_eq!(
        candidate.revalidate(&changed_slot, owner(1), &req),
        Err(E::Roster(P::AllocationChanged))
    );
    let mut obs = observation(1, vec![]);
    obs.realm = realm(2);
    let wrong_realm = NativePinnedRosterView::new_trusted(obs).unwrap();
    assert_eq!(
        candidate.revalidate(&wrong_realm, owner(1), &req),
        Err(E::Roster(P::Roster(R::WrongRealm)))
    );
    let mut changed = req.clone();
    changed.profile_id = "windows-nls".to_owned();
    assert_eq!(
        candidate.revalidate(&old, owner(1), &changed),
        Err(E::Roster(P::RequestMismatch))
    );
    assert_eq!(
        plan_native_pinned_birth_candidate(&old, owner(1), &changed, CLOCK),
        Err(E::Roster(P::Profile(
            NativeEncodedNameError::UnsupportedProfile
        )))
    );
    for world in [true, false] {
        let mut obs = observation(1, vec![]);
        if world {
            obs.world_revision = 9;
        } else {
            obs.accounts[0].revision = 11;
        }
        let stale = NativePinnedRosterView::new_trusted(obs).unwrap();
        assert_eq!(
            candidate.revalidate(&stale, owner(1), &req),
            Err(E::Roster(P::Roster(R::StaleVersion)))
        );
    }
    let mut obs = observation(1, vec![]);
    obs.accounts.remove(0);
    let no_owner = NativePinnedRosterView::new_trusted(obs).unwrap();
    assert_eq!(
        candidate.revalidate(&no_owner, owner(1), &req),
        Err(E::Roster(P::Roster(R::UnknownAccount)))
    );
    assert_eq!(
        plan_native_pinned_birth_candidate(&view(65536, vec![]), owner(1), &req, CLOCK),
        Err(E::Roster(P::Roster(R::IdExhausted)))
    );
    assert_eq!(
        plan_native_pinned_birth_candidate(&old, owner(1), &req, -1),
        Err(E::Profile(FreshRoleProfileError::InvalidCreationTime))
    );
    assert_eq!(
        candidate.commit_blocker(),
        NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
    );
}
