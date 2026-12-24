use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRealmRosterView, NativeRosterAccount, NativeRosterCompleteness, NativeRosterError as R,
    NativeRosterMember, NativeRosterObservation, NativeRosterRequest,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_roster::{
        NativePinnedRosterCompleteness, NativePinnedRosterError as E, NativePinnedRosterMember,
        NativePinnedRosterObservation, NativePinnedRosterRequest, NativePinnedRosterView,
    },
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn account(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}
fn accounts() -> Vec<NativeRosterAccount> {
    vec![
        NativeRosterAccount {
            owner: account(1),
            revision: 10,
        },
        NativeRosterAccount {
            owner: account(2),
            revision: 20,
        },
    ]
}
fn member(owner: u64, identifier: u64, slot: u8, raw: &[u8]) -> NativePinnedRosterMember {
    NativePinnedRosterMember {
        realm: realm(1),
        owner: account(owner),
        id: id(identifier),
        slot,
        name: name(raw),
        birth_career: NativeBirthCareer::from_raw_creation(0, 1).unwrap(),
    }
}
fn observation(
    limit: i32,
    next: i32,
    members: Vec<NativePinnedRosterMember>,
) -> NativePinnedRosterObservation {
    NativePinnedRosterObservation {
        completeness: NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm,
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        world_revision: 8,
        next_id: next,
        configured_max: limit,
        accounts: accounts(),
        members,
    }
}
fn view(limit: i32, next: i32, members: Vec<NativePinnedRosterMember>) -> NativePinnedRosterView {
    NativePinnedRosterView::new_trusted(observation(limit, next, members)).unwrap()
}
fn request(owner: u64, raw: &[u8]) -> NativePinnedRosterRequest {
    NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.to_owned(),
        owner: account(owner),
        expected_world_revision: 8,
        expected_account_revision: owner * 10,
        name: name(raw),
        job: 0,
        raw_branch: 1,
    }
}

#[test]
fn cjk_global_name_and_exact_raw_candidate() {
    // Actual C# oracle: 六个限定字节汉字/非BMP, no guessed encoding.
    let cjk = [0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
    let distinct = [0xbd, 0xc7, 0xc9, 0xab, 0xd2, 0xd2];
    let supplement = [0x95, 0x32, 0x82, 0x36];
    let roster = view(
        50,
        1,
        vec![member(2, 19, 0, &cjk), member(1, 10, 4, &distinct)],
    );
    let before = roster.clone();
    assert!(
        !roster
            .observe_name_available(realm(1), PROFILE, account(1), &name(&cjk))
            .unwrap()
    );
    assert!(
        !roster
            .observe_name_available(realm(1), PROFILE, account(2), &name(&distinct))
            .unwrap()
    );
    assert!(
        roster
            .observe_name_available(realm(1), PROFILE, account(1), &name(&supplement))
            .unwrap()
    );
    assert_eq!(
        roster.plan_allocation(account(1), &request(1, &cjk)),
        Err(E::Roster(R::NameTaken))
    );
    let req = request(1, &supplement);
    let plan = roster.plan_allocation(account(1), &req).unwrap();
    assert_eq!(plan.member().name.raw(), &supplement);
    assert_eq!(plan.member().name.decoded(), "\u{20000}");
    assert_eq!(plan.member().slot, 0);
    assert_eq!(plan.member().id, id(20));
    assert_eq!(plan.roster_index(), 0);
    assert_eq!(plan.proposed_next_id(), 21);
    assert_eq!(plan.proposed_world_revision(), 9);
    assert_eq!(plan.proposed_account_revision(), 11);
    assert_eq!(plan.revalidate(&roster, account(1), &req), Ok(()));
    assert_eq!(roster, before);
    assert_eq!(
        roster.observe_roster_index(realm(1), PROFILE, account(1), id(10)),
        Ok(Some(0))
    );
    assert_eq!(
        roster.observe_roster_index(realm(1), PROFILE, account(1), id(19)),
        Ok(None)
    );
    assert!(
        roster
            .observe_name_available(realm(1), PROFILE, account(1), &name(&supplement))
            .unwrap()
    );
}

#[test]
fn global_ordinal_equivalence_and_distinct_pairs_from_actual_dotnet() {
    // All these exact byte pairs are from actual C# run51653018211/job159663477981.
    let equal: &[(&[u8], &[u8])] = &[
        (b"ABC", b"aBc"),
        (&[0xa3, 0xc1], &[0xa3, 0xe1]),
        (&[0xa8, 0xa6], &[0x81, 0x30, 0x87, 0x37]),
        (&[0xa6, 0xb2], &[0xa6, 0xd2]),
        (&[0x81, 0x30, 0xcb, 0x39], &[0xa6, 0xd2]),
        (&[0x90, 0x30, 0xe7, 0x34], &[0x90, 0x30, 0xeb, 0x34]),
    ];
    for &(one, two) in equal {
        let roster = view(50, 2, vec![member(1, 1, 0, one)]);
        assert!(
            !roster
                .observe_name_available(realm(1), PROFILE, account(2), &name(two))
                .unwrap()
        );
        assert_eq!(
            roster.plan_allocation(account(2), &request(2, two)),
            Err(E::Roster(R::NameTaken))
        );
        let duplicate = observation(50, 3, vec![member(1, 1, 0, one), member(2, 2, 0, two)]);
        assert_eq!(
            NativePinnedRosterView::new_trusted(duplicate),
            Err(E::Roster(R::InvalidRoster))
        );
    }
    let distinct: &[(&[u8], &[u8])] = &[
        (b" A", b"A"),
        (b"A ", b"A"),
        (&[0xa3, 0xc1], b"A"),
        (&[0xa8, 0xa6], &[0x65, 0x81, 0x30, 0xbc, 0x37]),
        (&[0x81, 0x30, 0x89, 0x38], b"SS"),
        (&[0x81, 0x30, 0x89, 0x38], &[0x81, 0x35, 0xfe, 0x32]),
        (b"I", &[0x81, 0x30, 0x90, 0x33]),
        (b"i", &[0x81, 0x30, 0x90, 0x32]),
        (b"K", &[0x81, 0x36, 0xbf, 0x32]),
        (b"S", &[0x81, 0x30, 0x97, 0x37]),
    ];
    for &(one, two) in distinct {
        let roster = view(50, 2, vec![member(1, 1, 0, one)]);
        assert!(
            roster
                .observe_name_available(realm(1), PROFILE, account(2), &name(two))
                .unwrap()
        );
        assert_eq!(
            roster
                .plan_allocation(account(2), &request(2, two))
                .unwrap()
                .member()
                .name
                .raw(),
            two
        );
        assert!(
            NativePinnedRosterView::new_trusted(observation(
                50,
                3,
                vec![member(1, 1, 0, one), member(2, 2, 0, two)]
            ))
            .is_ok()
        );
    }
}

#[test]
fn incomplete_and_other_profile_authority_rejected() {
    let mut obs = observation(50, 1, vec![]);
    obs.completeness = NativePinnedRosterCompleteness::Unknown;
    assert_eq!(
        NativePinnedRosterView::new_trusted(obs),
        Err(E::Roster(R::IncompleteAuthority))
    );
    for profile in ["closed-ascii", "windows-nls", "unknown"] {
        let mut obs = observation(50, 1, vec![]);
        obs.profile_id = profile.to_owned();
        assert_eq!(
            NativePinnedRosterView::new_trusted(obs),
            Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
        );
    }
    let roster = view(50, 1, vec![]);
    let mut req = request(1, b"Name");
    req.profile_id = "windows-nls".to_owned();
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
    );
    assert_eq!(
        roster.observe_name_available(realm(1), "closed-ascii", account(1), &name(b"Name")),
        Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
    );
    assert_eq!(
        roster.observe_account_roster(realm(1), "windows-nls", account(1)),
        Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
    );
    assert_eq!(
        NativeEncodedRoleName::new(roster.profile(), &[0x81]),
        Err(NativeEncodedNameError::NonCanonicalEncoding)
    );
}

#[test]
fn invalid_identity_indices_and_foreign_members_rejected() {
    for members in [
        vec![member(1, 1, 0, b"A"), member(1, 2, 0, b"B")],
        vec![member(1, 1, 0, b"A"), member(2, 1, 0, b"B")],
        vec![member(3, 1, 0, b"A")],
        vec![member(1, 65536, 0, b"A")],
        vec![member(1, 1, 50, b"A")],
        vec![NativePinnedRosterMember {
            realm: realm(2),
            ..member(1, 1, 0, b"A")
        }],
    ] {
        assert_eq!(
            NativePinnedRosterView::new_trusted(observation(50, 1, members)),
            Err(E::Roster(R::InvalidRoster))
        );
    }
    let mut obs = observation(50, 1, vec![]);
    obs.accounts.push(NativeRosterAccount {
        owner: account(1),
        revision: 0,
    });
    assert_eq!(
        NativePinnedRosterView::new_trusted(obs),
        Err(E::Roster(R::InvalidRoster))
    );
}

#[test]
fn complete_profile_scope_versions_and_exact_candidate_request() {
    let roster = view(50, 1, vec![]);
    let exact = request(1, &[0xa3, 0xc1]);
    let proposal = roster.plan_allocation(account(1), &exact).unwrap();
    let differently_spelled = request(1, &[0xa3, 0xe1]);
    assert!(exact.name.ordinal_ignore_case_eq(&differently_spelled.name));
    assert_eq!(
        proposal.revalidate(&roster, account(1), &differently_spelled),
        Err(E::RequestMismatch)
    );
    assert_eq!(
        proposal.revalidate(&roster, account(2), &exact),
        Err(E::Roster(R::WrongOwner))
    );
    assert_eq!(
        roster.plan_allocation(account(3), &request(3, b"New")),
        Err(E::Roster(R::UnknownAccount))
    );
    let mut req = request(1, b"New");
    req.realm = realm(2);
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::Roster(R::WrongRealm))
    );
    req.realm = realm(1);
    req.expected_world_revision = 7;
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::Roster(R::StaleVersion))
    );
    req.expected_world_revision = 8;
    req.expected_account_revision = 11;
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::Roster(R::StaleVersion))
    );
    // Pure planners do not reserve. Hypothetical current state confirms old request is stale.
    let other = roster
        .plan_allocation(account(2), &request(2, &[0xa3, 0xe1]))
        .unwrap();
    assert_eq!(proposal.member().id, other.member().id);
    let mut updated = observation(
        50,
        proposal.proposed_next_id() as i32,
        vec![proposal.member().clone()],
    );
    updated.world_revision = proposal.proposed_world_revision();
    updated.accounts[0].revision = proposal.proposed_account_revision();
    let current = NativePinnedRosterView::new_trusted(updated).unwrap();
    assert_eq!(
        proposal.revalidate(&current, account(1), &exact),
        Err(E::Roster(R::StaleVersion))
    );
    let mut competing = other.request().clone();
    competing.expected_world_revision = 9;
    assert_eq!(
        current.plan_allocation(account(2), &competing),
        Err(E::Roster(R::NameTaken))
    );
    // Even an incorrectly version-reused observer cannot silently accept a changed allocation.
    let different = view(50, 2, vec![]);
    assert_eq!(
        proposal.revalidate(&different, account(1), &exact),
        Err(E::AllocationChanged)
    );
}

#[test]
fn slot_highwater_and_checked_revisions() {
    for (configured, expected) in [
        (-1, 0),
        (0, 0),
        (1, 1),
        (31, 31),
        (32, 50),
        (33, 33),
        (50, 50),
        (100, 50),
    ] {
        assert_eq!(view(configured, 1, vec![]).limit(), expected);
    }
    assert_eq!(
        view(0, 1, vec![]).plan_allocation(account(1), &request(1, b"Name")),
        Err(E::Roster(R::RosterFull))
    );
    let full: Vec<_> = (0..50)
        .map(|slot| member(1, u64::from(slot) + 1, slot, format!("R{slot}").as_bytes()))
        .collect();
    assert_eq!(
        view(32, 51, full).plan_allocation(account(1), &request(1, b"Name")),
        Err(E::Roster(R::RosterFull))
    );
    let sparse = view(1, 1, vec![member(1, 4, 9, b"Old")]);
    assert_eq!(
        sparse
            .observe_account_roster(realm(1), PROFILE, account(1))
            .unwrap()[0]
            .slot,
        9
    );
    assert_eq!(
        sparse
            .plan_allocation(account(1), &request(1, b"Name"))
            .unwrap()
            .member()
            .slot,
        0
    );
    let last = view(50, 1, vec![member(2, 65534, 0, b"High")])
        .plan_allocation(account(1), &request(1, b"Last"))
        .unwrap();
    assert_eq!(last.member().id, id(65535));
    assert_eq!(last.proposed_next_id(), 65536);
    for exhausted in [
        view(50, 65536, vec![]),
        view(50, 1, vec![member(2, 65535, 0, b"High")]),
    ] {
        assert_eq!(
            exhausted.plan_allocation(account(1), &request(1, b"Name")),
            Err(E::Roster(R::IdExhausted))
        );
    }
    for world_max in [false, true] {
        let mut obs = observation(50, 1, vec![]);
        let mut req = request(1, b"Name");
        if world_max {
            obs.world_revision = u64::MAX;
            req.expected_world_revision = u64::MAX;
        } else {
            obs.accounts[0].revision = u64::MAX;
            req.expected_account_revision = u64::MAX;
        }
        assert_eq!(
            NativePinnedRosterView::new_trusted(obs)
                .unwrap()
                .plan_allocation(account(1), &req),
            Err(E::Roster(R::RevisionOverflow))
        );
    }
}

#[test]
fn differential_ascii_subset_identity_rules_and_names() {
    // The ASCII legacy implementation is not modified; compare both pure views on identical data.
    for configured in [0, 1, 5, 32, 50] {
        for next in [-5, 1, 25, 65535, 65536] {
            let encoded_members = vec![
                member(1, 10, 0, b"First"),
                member(1, 12, 4, b"Third"),
                member(2, 20, 0, b"HisName"),
            ];
            let ascii_members = encoded_members
                .iter()
                .map(|m| NativeRosterMember {
                    realm: m.realm,
                    owner: m.owner,
                    id: m.id,
                    slot: m.slot,
                    name: NativeAsciiRoleName::new(m.name.raw()).unwrap(),
                    birth_career: m.birth_career,
                })
                .collect();
            let ascii = NativeRealmRosterView::new_trusted(NativeRosterObservation {
                completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
                realm: realm(1),
                world_revision: 8,
                next_id: next,
                configured_max: configured,
                accounts: accounts(),
                members: ascii_members,
            })
            .unwrap();
            let pinned = view(configured, next, encoded_members);
            assert_eq!(pinned.limit(), ascii.limit());
            for raw in [
                b"first".as_slice(),
                b"HisNAME",
                b" Fresh ",
                b"Fresh",
                b" Third",
            ] {
                for owner in [1, 2] {
                    let req = request(owner, raw);
                    let ascii_req = NativeRosterRequest {
                        realm: req.realm,
                        owner: req.owner,
                        expected_world_revision: req.expected_world_revision,
                        expected_account_revision: req.expected_account_revision,
                        name: NativeAsciiRoleName::new(raw).unwrap(),
                        job: req.job,
                        raw_branch: req.raw_branch,
                    };
                    assert_eq!(
                        pinned
                            .observe_name_available(realm(1), PROFILE, account(owner), &req.name)
                            .unwrap(),
                        ascii
                            .observe_name_available(realm(1), account(owner), &ascii_req.name)
                            .unwrap()
                    );
                    let a = ascii.plan_allocation(account(owner), &ascii_req);
                    let b = pinned.plan_allocation(account(owner), &req);
                    match (a, b) {
                        (Err(old), Err(new)) => assert_eq!(new, E::Roster(old)),
                        (Ok(old), Ok(new)) => {
                            assert_eq!(
                                (
                                    old.member().id,
                                    old.member().slot,
                                    old.member().birth_career
                                ),
                                (
                                    new.member().id,
                                    new.member().slot,
                                    new.member().birth_career
                                )
                            );
                            assert_eq!(old.member().name.raw().as_bytes(), new.member().name.raw());
                            assert_eq!(old.roster_index(), new.roster_index());
                            assert_eq!(
                                (
                                    old.proposed_next_id(),
                                    old.proposed_world_revision(),
                                    old.proposed_account_revision()
                                ),
                                (
                                    new.proposed_next_id(),
                                    new.proposed_world_revision(),
                                    new.proposed_account_revision()
                                )
                            );
                        }
                        (a, b) => panic!("ASCII subset divergence: {a:?} {b:?}"),
                    }
                }
            }
        }
    }
}
