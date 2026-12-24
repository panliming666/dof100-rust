use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryPinnedTutorialStart, NativePinnedCommittedRoleRecord,
        SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_birth_codec::NativeBirthCodecError,
    native_pinned_birth_codec::{NativePinnedBirthCodec, NativePinnedBirthCodecError},
    native_pinned_live_codec::{
        MAX_NATIVE_PINNED_LIVE_BYTES, NativePinnedLiveCodec, NativePinnedLiveCodecError as E,
    },
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(nz(n))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn repo() -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(1),
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 10,
                wallet: Some(SyntheticCeraSeed {
                    amount: 1500,
                    revision: 7,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap()
}
fn birth(
    store: &MemoryNativeBirthRepository,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedCommittedRoleRecord {
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let req = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.into(),
        owner: owner(1),
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw)
            .unwrap(),
        job,
        raw_branch: branch,
    };
    let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    store
        .commit_pinned_birth(owner(1), &candidate, before.wallet())
        .unwrap()
        .role()
        .clone()
}
fn loaded(store: &MemoryNativeBirthRepository, id: CharacterId) -> NativePinnedCommittedRoleRecord {
    store
        .load_pinned_role(realm(1), PROFILE, owner(1), id)
        .unwrap()
}
fn move_one(
    store: &MemoryNativeBirthRepository,
    role: &NativePinnedCommittedRoleRecord,
    index: usize,
    target: StarterMoveTarget,
) -> NativePinnedCommittedRoleRecord {
    let selected = store
        .select_pinned_starter_role(
            realm(1),
            PROFILE,
            owner(1),
            role.identity().id,
            role.revision(),
        )
        .unwrap();
    let live = selected.role().live_starter();
    let item = live.instances()[index];
    let req = StarterMoveRequest {
        scope: live.scope(),
        local_id: item.local_id,
        item: item.item,
        source: item.position,
        target,
    };
    let receipt = store
        .commit_pinned_starter_move(realm(1), PROFILE, owner(1), &selected, req)
        .unwrap();
    assert_eq!(loaded(store, role.identity().id), *receipt.role());
    receipt.role().clone()
}
fn finish_tutorial(
    store: &MemoryNativeBirthRepository,
    role: &NativePinnedCommittedRoleRecord,
) -> NativePinnedCommittedRoleRecord {
    let mut session = store
        .start_pinned_tutorial(
            owner(1),
            MemoryPinnedTutorialStart {
                realm: realm(1),
                profile_id: PROFILE.into(),
                character: role.identity().id,
                expected_role_revision: role.revision(),
                run: nz(1),
                dungeon: ordinary_tutorial(role.birth_profile().career().job())
                    .unwrap()
                    .dungeon,
            },
        )
        .unwrap();
    let first = session.route().rooms[0];
    session
        .observe_loaded(session.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = session
        .route()
        .rooms
        .iter()
        .find(|r| r.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
    let receipt = store
        .commit_pinned_tutorial(realm(1), PROFILE, owner(1), &session)
        .unwrap();
    assert_eq!(loaded(store, role.identity().id), *receipt.role());
    receipt.role().clone()
}
fn codec() -> NativePinnedLiveCodec {
    NativePinnedLiveCodec::new(nz(1), PROFILE).unwrap()
}
fn roundtrip(codec: &NativePinnedLiveCodec, role: &NativePinnedCommittedRoleRecord) -> Vec<u8> {
    let bytes = codec.encode(role).unwrap();
    let payload = codec
        .decode(&bytes, role.identity(), role.revision())
        .unwrap();
    assert_eq!(payload.identity(), role.identity());
    assert_eq!(payload.revision(), role.revision());
    assert_eq!(payload.tutorial_finished(), role.tutorial_finished());
    assert_eq!(payload.birth().profile(), role.birth_profile());
    assert_eq!(payload.birth().items(), role.items());
    assert_eq!(payload.live_starter(), role.live_starter());
    assert!(payload.raw_accepted_quests().is_empty());
    assert!(payload.raw_completed_quests().is_empty());
    bytes
}
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |acc, &byte| {
        let mut v = acc ^ u32::from(byte);
        for _ in 0..8 {
            v = (v >> 1) ^ if v & 1 != 0 { 0xedb88320 } else { 0 };
        }
        v
    })
}
fn repair_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = crc(&bytes[..end]).to_le_bytes();
    bytes[end..].copy_from_slice(&crc);
}

#[test]
fn actual_tutorial_and_move_with_separate_revisions_and_return_to_initial() {
    for raw in [CJK, NON_BMP] {
        let store = repo();
        let birth = birth(&store, raw, 0, 1);
        let npl = codec();
        let npb = NativePinnedBirthCodec::new(nz(1), PROFILE).unwrap();
        let initial = roundtrip(&npl, &birth);
        let history = npb.encode(&birth).unwrap();
        let len = u32::from_le_bytes(initial[22..26].try_into().unwrap()) as usize;
        assert_eq!(&initial[26..26 + len], history.as_slice());
        let tutorial = finish_tutorial(&store, &birth);
        assert_eq!(
            (
                tutorial.revision(),
                tutorial.live_starter().scope().revision
            ),
            (1, 0)
        );
        assert!(tutorial.tutorial_finished());
        let after_tutorial = roundtrip(&npl, &tutorial);
        assert_ne!(after_tutorial, initial);
        assert_eq!(
            npb.encode(&tutorial),
            Err(NativePinnedBirthCodecError::Codec(
                NativeBirthCodecError::NotFreshBirth
            ))
        );
        let moved = move_one(&store, &tutorial, 0, StarterMoveTarget::EmptyBag(3));
        assert_eq!(
            (moved.revision(), moved.live_starter().scope().revision),
            (2, 1)
        );
        assert_eq!(
            moved.live_starter().instances()[0].position,
            Position::Bag(3)
        );
        let after_move = roundtrip(&npl, &moved);
        assert_ne!(after_move, after_tutorial);
        let restored = move_one(&store, &moved, 0, StarterMoveTarget::AutoWear);
        assert_eq!(
            (
                restored.revision(),
                restored.live_starter().scope().revision
            ),
            (3, 2)
        );
        assert_eq!(
            restored.live_starter().instances(),
            birth.items().instances()
        );
        let returned = roundtrip(&npl, &restored);
        assert_ne!(returned, initial);
        assert_ne!(returned, after_tutorial);
        assert_eq!(
            npl.decode(&after_move, restored.identity(), restored.revision()),
            Err(E::RevisionMismatch)
        );
        assert_eq!(
            npb.encode(&restored),
            Err(NativePinnedBirthCodecError::Codec(
                NativeBirthCodecError::NotFreshBirth
            ))
        );
    }
}

#[test]
fn all_77_actual_closed_births_move_two_items_and_roundtrip_exact_live_state() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let npl = codec();
    let mut count = 0;
    for (job, branches) in counts.into_iter().enumerate() {
        for branch in 0..branches {
            let store = repo();
            let birth = birth(&store, CJK, job as u8, branch);
            let a = move_one(&store, &birth, 0, StarterMoveTarget::EmptyBag(40));
            let b = move_one(&store, &a, 1, StarterMoveTarget::EmptyBag(3));
            roundtrip(&npl, &b);
            let c = move_one(&store, &b, 0, StarterMoveTarget::AutoWear);
            roundtrip(&npl, &c);
            assert_eq!(c.revision(), 3);
            assert_eq!(c.live_starter().scope().revision, 3);
            assert_eq!(c.live_starter().instances()[1].position, Position::Bag(3));
            count += 1;
        }
    }
    assert_eq!(count, 77);
}

#[test]
fn crc_recomputed_scope_revision_parity_overflow_and_unsupported_items_reject() {
    let store = repo();
    let birth = birth(&store, CJK, 0, 1);
    let tutorial = finish_tutorial(&store, &birth);
    let moved = move_one(&store, &tutorial, 0, StarterMoveTarget::EmptyBag(3));
    let npl = codec();
    let bytes = roundtrip(&npl, &moved);
    let live = 26 + u32::from_le_bytes(bytes[22..26].try_into().unwrap()) as usize;
    let mut bad = bytes.clone();
    bad[live..live + 8].copy_from_slice(&2_u64.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(npl.decode(&bad, moved.identity(), 2), Err(E::ScopeMismatch));
    let mut bad = bytes.clone();
    bad[live + 8..live + 16].copy_from_slice(&101_u64.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(npl.decode(&bad, moved.identity(), 2), Err(E::ScopeMismatch));

    // Same external role revision, but incorrect independent asset revision.
    let mut bad = bytes.clone();
    bad[live + 16..live + 24].copy_from_slice(&0_u64.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, moved.identity(), 2),
        Err(E::RevisionMismatch)
    );
    // Keep role_rev=asset_rev+true, but asset_rev too small for one bagged item.
    bad[14..22].copy_from_slice(&1_u64.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, moved.identity(), 1),
        Err(E::RevisionMismatch)
    );
    // Two moves cannot end with exactly one bagged item.
    bad[14..22].copy_from_slice(&3_u64.to_le_bytes());
    bad[live + 16..live + 24].copy_from_slice(&2_u64.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, moved.identity(), 3),
        Err(E::RevisionMismatch)
    );
    bad[14..22].copy_from_slice(&u64::MAX.to_le_bytes());
    bad[live + 16..live + 24].copy_from_slice(&u64::MAX.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, moved.identity(), u64::MAX),
        Err(E::RevisionMismatch)
    );
    // All deterministic live item fields and explicit empty state must agree.
    let first = live + 34;
    for at in [
        live + 24,
        live + 33,
        first,
        first + 8,
        first + 19,
        first + 20,
        first + 22,
        first + 23,
        bytes.len() - 5,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        repair_crc(&mut bad);
        assert_eq!(
            npl.decode(&bad, moved.identity(), 2),
            Err(E::UnsupportedState),
            "byte {at}"
        );
    }
    let mut bad = bytes.clone();
    bad[first + 17..first + 19].copy_from_slice(&2_u16.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, moved.identity(), 2),
        Err(E::UnsupportedState)
    );

    // Two bagged items but duplicate positions: parity alone cannot accept it.
    let two = move_one(&store, &moved, 1, StarterMoveTarget::EmptyBag(4));
    let mut bad = roundtrip(&npl, &two);
    bad[first + 24 + 17..first + 24 + 19].copy_from_slice(&3_u16.to_le_bytes());
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, two.identity(), 3),
        Err(E::UnsupportedState)
    );
}

#[test]
fn crc_truncation_profile_scope_outer_version_and_legacy_format_reject() {
    let store = repo();
    let birth = birth(&store, NON_BMP, 11, 4);
    let npl = codec();
    let bytes = roundtrip(&npl, &birth);
    for cut in 0..bytes.len() {
        assert!(npl.decode(&bytes[..cut], birth.identity(), 0).is_err());
    }
    for index in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[index] ^= 1;
        assert_eq!(
            npl.decode(&bad, birth.identity(), 0),
            Err(E::ChecksumMismatch)
        );
    }
    let mut bad = bytes.clone();
    bad[4] = 2;
    repair_crc(&mut bad);
    assert_eq!(
        npl.decode(&bad, birth.identity(), 0),
        Err(E::UnsupportedVersion)
    );
    assert_eq!(
        NativePinnedLiveCodec::new(nz(2), PROFILE)
            .unwrap()
            .decode(&bytes, birth.identity(), 0),
        Err(E::RulesMismatch)
    );
    assert!(NativePinnedLiveCodec::new(nz(1), "unknown").is_err());
    let mut wrong = birth.identity().clone();
    wrong.owner = owner(2);
    assert!(matches!(npl.decode(&bytes, &wrong, 0), Err(E::Birth(_))));
    wrong = birth.identity().clone();
    wrong.realm = realm(2);
    assert!(matches!(npl.decode(&bytes, &wrong, 0), Err(E::Birth(_))));
    assert_eq!(
        npl.decode(
            &vec![0; MAX_NATIVE_PINNED_LIVE_BYTES + 1],
            birth.identity(),
            0
        ),
        Err(E::TooLarge)
    );
    let mut trailing = bytes.clone();
    trailing.insert(bytes.len() - 4, 0);
    repair_crc(&mut trailing);
    assert_eq!(
        npl.decode(&trailing, birth.identity(), 0),
        Err(E::TrailingData)
    );
    let npb = NativePinnedBirthCodec::new(nz(1), PROFILE).unwrap();
    assert_eq!(
        npb.decode(&bytes, birth.identity(), 0),
        Err(NativePinnedBirthCodecError::Codec(
            NativeBirthCodecError::InvalidMagic
        ))
    );
    assert_eq!(
        npl.decode(&npb.encode(&birth).unwrap(), birth.identity(), 0),
        Err(E::InvalidMagic)
    );
}

fn pure_selection(
    role: &NativePinnedCommittedRoleRecord,
) -> dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection {
    dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection {
        realm: role.identity().realm,
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}

fn pure_move(
    role: &NativePinnedCommittedRoleRecord,
    index: usize,
    target: StarterMoveTarget,
) -> StarterMoveRequest {
    let live = role.live_starter();
    let row = live.instances()[index];
    StarterMoveRequest {
        scope: live.scope(),
        local_id: row.local_id,
        item: row.item,
        source: row.position,
        target,
    }
}

#[test]
fn sealed_birth_preparation_matches_actual_memory_commit_without_claiming_it() {
    let store = repo();
    let before = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let req = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.into(),
        owner: owner(1),
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            NON_BMP,
        )
        .unwrap(),
        job: 11,
        raw_branch: 4,
    };
    let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    let npl = codec();
    let prepared = npl.prepare_uncommitted_birth(&candidate).unwrap();
    assert_eq!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap(),
        before
    );
    assert!(prepared.payload().raw_accepted_quests().is_empty());
    assert_eq!(prepared.payload().revision(), 0);
    assert!(!prepared.payload().tutorial_finished());
    assert_eq!(prepared.payload().birth().profile(), candidate.profile());
    let actual = store
        .commit_pinned_birth(owner(1), &candidate, before.wallet())
        .unwrap();
    let npb = NativePinnedBirthCodec::new(nz(1), PROFILE).unwrap();
    assert_eq!(npb.encode(actual.role()).unwrap(), prepared.birth_bytes());
    assert_eq!(npl.encode(actual.role()).unwrap(), prepared.live_bytes());
    assert_eq!(
        npl.decode(prepared.live_bytes(), actual.role().identity(), 0)
            .unwrap(),
        *prepared.payload()
    );
}

#[test]
fn pure_moves_match_actual_memory_worn_bag_wear_and_tutorial_split_exactly() {
    let npl = codec();
    for tutorial in [false, true] {
        let store = repo();
        let born = birth(&store, CJK, 0, 1);
        let before = if tutorial {
            finish_tutorial(&store, &born)
        } else {
            born.clone()
        };
        let input = npl
            .decode(
                &npl.encode(&before).unwrap(),
                before.identity(),
                before.revision(),
            )
            .unwrap();
        let selection = pure_selection(&before);
        let request = pure_move(&before, 0, StarterMoveTarget::EmptyBag(3));
        let pending = npl.plan_starter_move(&input, selection, request).unwrap();
        assert_eq!(pending.before(), &input);
        assert_eq!(pending.before_bytes(), npl.encode(&before).unwrap());
        assert_eq!(pending.after().revision(), before.revision() + 1);
        assert_eq!(pending.after().live_starter().scope().revision, 1);
        assert_eq!(pending.after().tutorial_finished(), tutorial);
        assert_eq!(pending.after().birth(), pending.before().birth());
        assert_eq!(pending.movement().to, Position::Bag(3));
        assert_eq!(
            npl.revalidate_starter_move(&input, selection, request, &pending),
            Ok(())
        );
        assert_eq!(loaded(&store, before.identity().id), before);

        let moved = move_one(&store, &before, 0, StarterMoveTarget::EmptyBag(3));
        assert_eq!(npl.encode(&moved).unwrap(), pending.after_bytes());
        let current = npl
            .decode(
                &npl.encode(&moved).unwrap(),
                moved.identity(),
                moved.revision(),
            )
            .unwrap();
        assert_eq!(&current, pending.after());
        let pending_return = npl
            .plan_starter_move(
                &current,
                pure_selection(&moved),
                pure_move(&moved, 0, StarterMoveTarget::AutoWear),
            )
            .unwrap();
        assert_eq!(
            pending_return.after().live_starter().instances(),
            born.items().instances()
        );
        assert_eq!(pending_return.after().live_starter().scope().revision, 2);
        assert_eq!(
            pending_return.after().revision(),
            if tutorial { 3 } else { 2 }
        );
        assert_eq!(loaded(&store, moved.identity().id), moved);
        let returned = move_one(&store, &moved, 0, StarterMoveTarget::AutoWear);
        assert_eq!(npl.encode(&returned).unwrap(), pending_return.after_bytes());
        assert_ne!(pending_return.after_bytes(), pending.before_bytes());
    }
}

#[test]
fn pure_transition_revalidation_rejects_changed_current_wrong_scope_request_and_versions() {
    use dof100_domain::native_starter_move::StarterMoveError;
    use dof100_storage::native_pinned_live_codec::NativePinnedLiveTransitionError as T;
    let npl = codec();
    let store = repo();
    let born = birth(&store, NON_BMP, 11, 4);
    let before = npl
        .decode(&npl.encode(&born).unwrap(), born.identity(), 0)
        .unwrap();
    let selection = pure_selection(&born);
    let request = pure_move(&born, 0, StarterMoveTarget::EmptyBag(3));
    let pending = npl.plan_starter_move(&before, selection, request).unwrap();
    for selected in [
        dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection {
            realm: realm(2),
            ..selection
        },
        dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection {
            owner: owner(2),
            ..selection
        },
        dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection {
            character: CharacterId::new(101).unwrap(),
            ..selection
        },
    ] {
        assert_eq!(
            npl.plan_starter_move(&before, selected, request),
            Err(T::WrongScope)
        );
    }
    let mut wrong_selection = selection;
    wrong_selection.expected_role_revision = 1;
    assert_eq!(
        npl.plan_starter_move(&before, wrong_selection, request),
        Err(T::StaleRole)
    );
    let mut wrong = request;
    wrong.scope.revision = 1;
    assert_eq!(
        npl.plan_starter_move(&before, selection, wrong),
        Err(T::Move(StarterMoveError::Stale))
    );
    wrong = request;
    wrong.source = Position::Bag(4);
    assert_eq!(
        npl.plan_starter_move(&before, selection, wrong),
        Err(T::Move(StarterMoveError::IdentityChanged))
    );
    wrong = request;
    wrong.target = StarterMoveTarget::EmptyBag(4);
    assert_eq!(
        npl.revalidate_starter_move(&before, selection, wrong, &pending),
        Err(T::RequestMismatch)
    );
    assert_eq!(
        NativePinnedLiveCodec::new(nz(2), PROFILE)
            .unwrap()
            .plan_starter_move(&before, selection, request),
        Err(T::Codec(E::RulesMismatch))
    );
    assert_eq!(loaded(&store, born.identity().id), born);

    let moved_a = move_one(&store, &born, 0, StarterMoveTarget::EmptyBag(3));
    let a = npl
        .decode(
            &npl.encode(&moved_a).unwrap(),
            moved_a.identity(),
            moved_a.revision(),
        )
        .unwrap();
    assert_eq!(
        npl.revalidate_starter_move(&a, selection, request, &pending),
        Err(T::StaleRole)
    );

    // Independent synthetic complete current states with equal identity/rev
    // but a different live position are not interchangeable before proof.
    let other = repo();
    let other_born = birth(&other, NON_BMP, 11, 4);
    let moved_b = move_one(&other, &other_born, 0, StarterMoveTarget::EmptyBag(4));
    let b = npl
        .decode(
            &npl.encode(&moved_b).unwrap(),
            moved_b.identity(),
            moved_b.revision(),
        )
        .unwrap();
    let ret_selection = pure_selection(&moved_a);
    let ret_request = pure_move(&moved_a, 0, StarterMoveTarget::AutoWear);
    let ret = npl
        .plan_starter_move(&a, ret_selection, ret_request)
        .unwrap();
    assert_eq!(
        npl.revalidate_starter_move(&b, ret_selection, ret_request, &ret),
        Err(T::CurrentChanged)
    );
    assert_eq!(loaded(&other, moved_b.identity().id), moved_b);
}

#[test]
fn maximum_role_revision_rejects_pure_move_without_overflow_or_publication() {
    use dof100_storage::native_pinned_live_codec::NativePinnedLiveTransitionError as T;
    let store = repo();
    let born = birth(&store, CJK, 0, 0);
    let actual = finish_tutorial(&store, &born);
    let npl = codec();
    let mut bytes = npl.encode(&actual).unwrap();
    let live = 26 + u32::from_le_bytes(bytes[22..26].try_into().unwrap()) as usize;
    // A structurally reachable synthetic *untrusted bytes* saturation
    // fixture, not an imported role or fabricated actual committed state.
    bytes[14..22].copy_from_slice(&u64::MAX.to_le_bytes());
    bytes[live + 16..live + 24].copy_from_slice(&(u64::MAX - 1).to_le_bytes());
    repair_crc(&mut bytes);
    let before = npl.decode(&bytes, actual.identity(), u64::MAX).unwrap();
    let mut selection = pure_selection(&actual);
    selection.expected_role_revision = u64::MAX;
    let mut request = pure_move(&actual, 0, StarterMoveTarget::AutoBag);
    request.scope = before.live_starter().scope();
    assert_eq!(
        npl.plan_starter_move(&before, selection, request),
        Err(T::RevisionOverflow)
    );
    assert_eq!(before.revision(), u64::MAX);
    assert_eq!(loaded(&store, actual.identity().id), actual);
}

#[test]
fn pure_tutorial_candidate_validates_exact_settled_run_and_matches_actual_memory() {
    use dof100_domain::native_tutorial::{NativeTutorialRun, TutorialError, TutorialScope};
    use dof100_storage::native_pinned_live_codec::NativePinnedLiveTransitionError as T;
    let store = repo();
    let born = birth(&store, CJK, 0, 0);
    let npl = codec();
    let before = npl
        .decode(&npl.encode(&born).unwrap(), born.identity(), 0)
        .unwrap();
    let select = pure_selection(&born);
    let origin = TutorialScope {
        owner: owner(1),
        character: born.identity().id,
        run: nz(42),
        revision: 0,
    };
    let dungeon = ordinary_tutorial(0).unwrap().dungeon;
    let mut run = NativeTutorialRun::start(origin, born.birth_profile(), dungeon).unwrap();
    let first = run.route().rooms[0];
    run.observe_loaded(run.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = run
        .route()
        .rooms
        .iter()
        .find(|row| row.map == run.route().boss_map)
        .unwrap();
    run.observe_loaded(run.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    let candidate = run
        .observe_settlement(run.scope(), boss.map, boss.enemies)
        .unwrap();
    let other = NativeTutorialRun::start(
        TutorialScope {
            run: nz(43),
            ..origin
        },
        born.birth_profile(),
        dungeon,
    )
    .unwrap();
    assert_eq!(
        npl.plan_tutorial_completion(&before, select, origin, &other, candidate),
        Err(T::Tutorial(TutorialError::WrongCompletion))
    );
    let pending = npl
        .plan_tutorial_completion(&before, select, origin, &run, candidate)
        .unwrap();
    assert!(pending.after().tutorial_finished());
    assert_eq!(pending.after().revision(), 1);
    assert_eq!(pending.after().live_starter(), before.live_starter());
    assert_eq!(pending.after().birth(), before.birth());
    assert_eq!(
        npl.revalidate_tutorial_completion(&before, select, origin, &run, candidate, &pending),
        Ok(())
    );
    assert_eq!(loaded(&store, born.identity().id), born);
    let after = finish_tutorial(&store, &born);
    assert_eq!(npl.encode(&after).unwrap(), pending.after_bytes());
    let after = npl
        .decode(pending.after_bytes(), born.identity(), 1)
        .unwrap();
    assert_eq!(
        npl.revalidate_tutorial_completion(&after, select, origin, &run, candidate, &pending),
        Err(T::StaleRole)
    );
}
