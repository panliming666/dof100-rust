use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRealmRosterView, NativeRosterAccount, NativeRosterCompleteness, NativeRosterError as E,
    NativeRosterMember, NativeRosterObservation, NativeRosterRequest,
};
use std::num::NonZeroU64;

fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(n).unwrap())
}
fn account(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn name(raw: &[u8]) -> NativeAsciiRoleName {
    NativeAsciiRoleName::new(raw).unwrap()
}
fn member(who: u64, n: u64, slot: u8, raw: &[u8]) -> NativeRosterMember {
    NativeRosterMember {
        realm: realm(1),
        owner: account(who),
        id: id(n),
        slot,
        name: name(raw),
        birth_career: NativeBirthCareer::from_raw_creation(0, 3).unwrap(),
    }
}
fn observation(
    configured_max: i32,
    next_id: i32,
    members: Vec<NativeRosterMember>,
) -> NativeRosterObservation {
    NativeRosterObservation {
        completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
        realm: realm(1),
        world_revision: 8,
        next_id,
        configured_max,
        accounts: vec![
            NativeRosterAccount {
                owner: account(1),
                revision: 10,
            },
            NativeRosterAccount {
                owner: account(2),
                revision: 20,
            },
        ],
        members,
    }
}
fn view(
    configured_max: i32,
    next_id: i32,
    members: Vec<NativeRosterMember>,
) -> NativeRealmRosterView {
    NativeRealmRosterView::new_trusted(observation(configured_max, next_id, members)).unwrap()
}
fn request(who: u64, raw: &[u8]) -> NativeRosterRequest {
    NativeRosterRequest {
        realm: realm(1),
        owner: account(who),
        expected_world_revision: 8,
        expected_account_revision: who * 10,
        name: name(raw),
        job: 0,
        raw_branch: 3,
    }
}

#[test]
fn ascii_name_shape_preserves_spaces_and_exact_case_key_without_claiming_unicode_support() {
    for raw in [
        b"A".as_slice(),
        b"Edge ".as_slice(),
        b" edge".as_slice(),
        b" AB cdefg12?".as_slice(),
    ] {
        let accepted = name(raw);
        assert_eq!(accepted.raw().as_bytes(), raw);
        assert_eq!(
            accepted.comparison_key(),
            accepted.raw().to_ascii_uppercase()
        );
    }
    for bad in [
        b"".as_slice(),
        b"  ".as_slice(),
        b"1234567890123".as_slice(),
        b"bad\n".as_slice(),
        b"bad\t".as_slice(),
        b"bad\0".as_slice(),
        b"bad\x7f".as_slice(),
        [0x81, 0x40].as_slice(),
        "中国".as_bytes(),
    ] {
        assert_eq!(NativeAsciiRoleName::new(bad), Err(E::UnsupportedName));
    }
    assert_eq!(
        name(b" Ab ").comparison_key(),
        name(b" aB ").comparison_key()
    );
    assert_ne!(name(b" Ab ").comparison_key(), name(b"Ab").comparison_key());
}

#[test]
fn exact_seventy_seven_canonical_birth_careers_and_two_raw_aliases() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut all = 0;
    for job in 0..=15 {
        for raw in 0..=5 {
            let result = NativeBirthCareer::from_raw_creation(job, raw);
            if raw < counts[usize::from(job)] {
                let career = result.unwrap();
                assert_eq!((career.job(), career.branch()), (job, raw));
                all += 1;
            } else if matches!(job, 9 | 10) && raw == 1 {
                assert_eq!(result.unwrap().branch(), 0);
            } else {
                assert_eq!(result, Err(E::UnsupportedCareer));
            }
        }
    }
    assert_eq!(all, 77);
    assert_eq!(
        NativeBirthCareer::from_raw_creation(16, 0),
        Err(E::UnsupportedCareer)
    );
    for raw in [6, 15, 16, 255] {
        assert_eq!(
            NativeBirthCareer::from_raw_creation(0, raw),
            Err(E::UnsupportedCareer)
        );
    }
}

#[test]
fn original_roster_limits_and_full_zero_cases() {
    for (configured, expected) in [
        (-7, 0),
        (0, 0),
        (1, 1),
        (31, 31),
        (32, 50),
        (33, 33),
        (49, 49),
        (50, 50),
        (99, 50),
    ] {
        assert_eq!(view(configured, 1, vec![]).limit(), expected);
    }
    let empty = view(0, 1, vec![]);
    assert_eq!(
        empty.plan_allocation(account(1), &request(1, b"one")),
        Err(E::RosterFull)
    );
    let all = (0..50)
        .map(|slot| member(1, u64::from(slot) + 1, slot, format!("R{slot}").as_bytes()))
        .collect();
    let full = view(32, 51, all);
    assert_eq!(
        full.plan_allocation(account(1), &request(1, b"extra")),
        Err(E::RosterFull)
    );
    assert_eq!(
        full.plan_allocation(account(2), &request(2, b"extra"))
            .unwrap()
            .member()
            .slot,
        0
    );
    let reduced = view(1, 20, vec![member(1, 10, 4, b"sparse")]);
    assert_eq!(
        reduced
            .observe_account_roster(realm(1), account(1))
            .unwrap()[0]
            .slot,
        4
    );
    assert_eq!(
        reduced
            .plan_allocation(account(1), &request(1, b"fresh"))
            .unwrap()
            .member()
            .slot,
        0
    );
}

#[test]
fn complete_authority_required_and_duplicate_identity_indices_rejected() {
    let mut unknown = observation(50, 1, vec![]);
    unknown.completeness = NativeRosterCompleteness::Unknown;
    assert_eq!(
        NativeRealmRosterView::new_trusted(unknown),
        Err(E::IncompleteAuthority)
    );
    for members in [
        vec![member(1, 10, 0, b"Same"), member(2, 11, 0, b"sAME")],
        vec![member(1, 10, 0, b"one"), member(1, 11, 0, b"two")],
        vec![member(1, 10, 0, b"one"), member(2, 10, 0, b"two")],
        vec![member(3, 10, 0, b"unknown")],
        vec![member(1, 65536, 0, b"over")],
        vec![member(1, 10, 50, b"over")],
        vec![NativeRosterMember {
            realm: realm(2),
            ..member(1, 10, 0, b"foreign")
        }],
    ] {
        assert_eq!(
            NativeRealmRosterView::new_trusted(observation(50, 1, members)),
            Err(E::InvalidRoster)
        );
    }
    let mut bad = observation(50, 1, vec![]);
    bad.accounts.push(NativeRosterAccount {
        owner: account(1),
        revision: 11,
    });
    assert_eq!(
        NativeRealmRosterView::new_trusted(bad),
        Err(E::InvalidRoster)
    );
}

#[test]
fn global_name_check_observes_only_and_sparse_roster_index_is_not_slot() {
    let roster = view(
        50,
        19,
        vec![
            member(2, 18, 0, b"HisName"),
            member(1, 13, 4, b"Third"),
            member(1, 11, 0, b"First"),
            member(1, 12, 2, b"Second"),
        ],
    );
    let unchanged = roster.clone();
    assert!(
        !roster
            .observe_name_available(realm(1), account(1), &name(b"hISnAME"))
            .unwrap()
    );
    assert!(
        roster
            .observe_name_available(realm(1), account(2), &name(b"fresh"))
            .unwrap()
    );
    assert!(
        roster
            .observe_name_available(realm(1), account(2), &name(b"fresh"))
            .unwrap()
    );
    assert_eq!(
        roster.observe_roster_index(realm(1), account(1), id(13)),
        Ok(Some(2))
    );
    assert_eq!(
        roster.observe_roster_index(realm(1), account(1), id(18)),
        Ok(None)
    );
    assert_eq!(
        roster.plan_allocation(account(1), &request(1, b"hisname")),
        Err(E::NameTaken)
    );
    let plan = roster
        .plan_allocation(account(1), &request(1, b" fresh "))
        .unwrap();
    assert_eq!(plan.member().owner, account(1));
    assert_eq!(plan.member().slot, 1);
    assert_eq!(plan.member().name.raw(), " fresh ");
    assert_eq!(plan.member().id, id(19));
    assert_eq!(plan.roster_index(), 1);
    assert_eq!(
        plan.ordered_account_roster()
            .iter()
            .map(|m| m.slot)
            .collect::<Vec<_>>(),
        vec![0, 1, 2, 4]
    );
    assert_eq!(
        (
            plan.proposed_next_id(),
            plan.proposed_world_revision(),
            plan.proposed_account_revision()
        ),
        (20, 9, 11)
    );
    assert_eq!(roster, unchanged);
    assert!(
        roster
            .observe_name_available(realm(1), account(1), &name(b" fresh "))
            .unwrap()
    );
}

#[test]
fn stale_owner_unknown_account_and_foreign_realm_fail_without_allocation() {
    let mut obs = observation(50, 1, vec![]);
    obs.realm = realm(2);
    let other = NativeRealmRosterView::new_trusted(obs).unwrap();
    let roster = view(50, 1, vec![member(1, 1, 0, b"Role")]);
    assert_eq!(
        roster.observe_name_available(realm(2), account(1), &name(b"Role")),
        Err(E::WrongRealm)
    );
    assert!(
        other
            .observe_name_available(realm(2), account(1), &name(b"Role"))
            .unwrap()
    );
    assert_eq!(
        roster.plan_allocation(account(2), &request(1, b"new")),
        Err(E::WrongOwner)
    );
    assert_eq!(
        roster.plan_allocation(account(99), &request(99, b"new")),
        Err(E::UnknownAccount)
    );
    let mut req = request(1, b"new");
    req.expected_world_revision = 7;
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::StaleVersion)
    );
    req.expected_world_revision = 8;
    req.expected_account_revision = 11;
    assert_eq!(
        roster.plan_allocation(account(1), &req),
        Err(E::StaleVersion)
    );
    req.expected_account_revision = 10;
    req.realm = realm(2);
    assert_eq!(roster.plan_allocation(account(1), &req), Err(E::WrongRealm));
}

#[test]
fn last_native_id_and_highwater_never_reuse_or_wrap() {
    let empty = view(50, -90, vec![]);
    assert_eq!(
        empty
            .plan_allocation(account(1), &request(1, b"first"))
            .unwrap()
            .member()
            .id,
        id(1)
    );
    let high = view(50, 1, vec![member(2, 65534, 0, b"HIGH")]);
    let last = high
        .plan_allocation(account(1), &request(1, b"last"))
        .unwrap();
    assert_eq!(last.member().id, id(65535));
    assert_eq!(last.proposed_next_id(), 65536);
    assert_eq!(
        view(50, 1, vec![member(2, 65535, 0, b"last")])
            .plan_allocation(account(1), &request(1, b"next")),
        Err(E::IdExhausted)
    );
    assert_eq!(
        view(50, 65536, vec![]).plan_allocation(account(1), &request(1, b"next")),
        Err(E::IdExhausted)
    );
    assert_eq!(
        view(50, i32::MAX, vec![]).plan_allocation(account(1), &request(1, b"next")),
        Err(E::IdExhausted)
    );
    assert_eq!(
        view(50, 99, vec![member(1, 5, 0, b"old")])
            .plan_allocation(account(1), &request(1, b"next"))
            .unwrap()
            .member()
            .id,
        id(99)
    );
}

#[test]
fn competing_proposals_are_not_reservations_and_new_authoritative_version_rejects_stale() {
    let initial = view(50, 1, vec![]);
    let a = initial
        .plan_allocation(account(1), &request(1, b"Name"))
        .unwrap();
    let b = initial
        .plan_allocation(account(2), &request(2, b"NAME"))
        .unwrap();
    let same = initial
        .plan_allocation(account(1), &request(1, b"Other"))
        .unwrap();
    assert_eq!(a.member().id, b.member().id);
    assert_eq!(a.member().slot, same.member().slot);
    assert!(
        initial
            .observe_name_available(realm(1), account(2), &name(b"name"))
            .unwrap()
    );
    // Explicit hypothetical fresh authoritative fixture, not an actual commit or ability to apply a plan.
    let mut next = observation(50, a.proposed_next_id() as i32, vec![a.member().clone()]);
    next.world_revision = a.proposed_world_revision();
    next.accounts[0].revision = a.proposed_account_revision();
    let current = NativeRealmRosterView::new_trusted(next).unwrap();
    assert_eq!(
        current.plan_allocation(account(2), &request(2, b"NAME")),
        Err(E::StaleVersion)
    );
    assert_eq!(
        current.plan_allocation(account(1), &request(1, b"Other")),
        Err(E::StaleVersion)
    );
    let mut fresh = request(2, b"NAME");
    fresh.expected_world_revision = 9;
    assert_eq!(
        current.plan_allocation(account(2), &fresh),
        Err(E::NameTaken)
    );
    fresh.name = name(b"Other");
    assert_eq!(
        current
            .plan_allocation(account(2), &fresh)
            .unwrap()
            .member()
            .id,
        id(2)
    );

    for world_max in [false, true] {
        let mut bad = observation(50, 1, vec![]);
        let mut request = request(1, b"new");
        if world_max {
            bad.world_revision = u64::MAX;
            request.expected_world_revision = u64::MAX;
        } else {
            bad.accounts[0].revision = u64::MAX;
            request.expected_account_revision = u64::MAX;
        }
        let view = NativeRealmRosterView::new_trusted(bad).unwrap();
        assert_eq!(
            view.plan_allocation(account(1), &request),
            Err(E::RevisionOverflow)
        );
    }
}
