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
