use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, ItemId, NativeAsciiRoleName,
    NativeBirthCareer, NativeRealmKey, NativeRosterRequest, QuestCatalog,
};
use dof100_storage::{
    SnapshotCodec, VersionedCharacter,
    memory_native_birth::{
        MemoryNativeBirthRepository, NativeBirthReceipt, SyntheticBirthAccount,
        SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_birth_codec::{MAX_NATIVE_BIRTH_BYTES, NativeBirthCodec, NativeBirthCodecError as E},
};
use std::num::NonZeroU64;

const NOW: i64 = 1766613600;
fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}
fn owner(value: u64) -> AccountId {
    AccountId::new(value).unwrap()
}
fn realm(value: u64) -> NativeRealmKey {
    NativeRealmKey::new(nz(value))
}

fn birth(job: u8, branch: u8, name: &[u8], created: i64, cera: i32) -> NativeBirthReceipt {
    let store = MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(1),
        world_revision: 8,
        next_id: 100,
        configured_max: 32,
        accounts: vec![SyntheticBirthAccount {
            owner: owner(1),
            roster_revision: 10,
            wallet: Some(SyntheticCeraSeed {
                amount: cera,
                revision: 7,
            }),
        }],
    })
    .unwrap();
    let request = NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: 8,
        expected_account_revision: 10,
        name: NativeAsciiRoleName::new(name).unwrap(),
        job,
        raw_branch: branch,
    };
    let observed = store.observe_account(realm(1), owner(1)).unwrap();
    let candidate = store.plan_birth(owner(1), &request, created).unwrap();
    let receipt = store
        .commit_birth(owner(1), &candidate, observed.wallet())
        .unwrap();
    assert_eq!(
        store
            .load_role(realm(1), owner(1), receipt.role().identity().id)
            .unwrap(),
        *receipt.role()
    );
    receipt
}
// Independent standard CRC32 so a rechecksummed malicious body still must
// pass canonical field equality.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(!0_u32, |acc, &byte| {
        let mut n = acc ^ u32::from(byte);
        for _ in 0..8 {
            n = (n >> 1) ^ if n & 1 != 0 { 0xedb88320 } else { 0 };
        }
        n
    }) ^ !0_u32
}
fn repair_checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = checksum(&bytes[..end]).to_le_bytes();
    bytes[end..].copy_from_slice(&crc);
}

#[test]
fn exact_all_original_careers_roundtrip_from_actual_memory_births() {
    let codec = NativeBirthCodec::new(nz(17));
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut total = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let receipt = birth(job as u8, branch, b"Fresh", NOW, 155);
            let role = receipt.role();
            let bytes = codec.encode(role).unwrap();
            assert_eq!(&bytes[..4], b"NRB1");
            assert_eq!(u16::from_le_bytes(bytes[4..6].try_into().unwrap()), 1);
            assert_eq!(u64::from_le_bytes(bytes[6..14].try_into().unwrap()), 17);
            let decoded = codec
                .decode(&bytes, role.identity(), role.revision())
                .unwrap();
            assert_eq!(decoded.identity(), role.identity());
            assert_eq!(decoded.profile(), role.birth_profile());
            assert_eq!(decoded.items(), role.items());
            assert_eq!(decoded.revision(), 0);
            assert_eq!(decoded.items().next_instance().get(), 7);
            assert!(decoded.raw_accepted_quests().is_empty());
            assert!(decoded.raw_completed_quests().is_empty());
            assert_eq!(codec.encode(role).unwrap(), bytes);
            total += 1;
            skills += decoded.profile().career().skills().len();
        }
    }
    assert_eq!((total, skills), (77, 970));
    for job in [9, 10] {
        let receipt = birth(job, 1, b"Alias", NOW, 0);
        let role = receipt.role();
        let decoded = codec
            .decode(&codec.encode(role).unwrap(), role.identity(), 0)
            .unwrap();
        assert_eq!(decoded.identity().birth_career.branch(), 0);
        assert_eq!(decoded.profile().career().branch(), 0);
    }
}

#[test]
fn complete_scoped_identity_and_generation_must_match_external_row() {
    let receipt = birth(0, 1, b"Fresh", NOW, 0);
    let role = receipt.role();
    let codec = NativeBirthCodec::new(nz(1));
    let bytes = codec.encode(role).unwrap();
    let identity = role.identity();
    let mut wrong = identity.clone();
    wrong.realm = realm(2);
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    wrong = identity.clone();
    wrong.owner = owner(2);
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    wrong = identity.clone();
    wrong.id = CharacterId::new(101).unwrap();
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    wrong = identity.clone();
    wrong.slot = identity.slot + 1;
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    wrong = identity.clone();
    wrong.name = NativeAsciiRoleName::new(b"fRESH").unwrap();
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    wrong = identity.clone();
    wrong.birth_career = NativeBirthCareer::from_raw_creation(11, 4).unwrap();
    assert_eq!(codec.decode(&bytes, &wrong, 0), Err(E::IdentityMismatch));
    assert_eq!(codec.decode(&bytes, identity, 1), Err(E::NotFreshBirth));
    assert_eq!(
        NativeBirthCodec::new(nz(2)).decode(&bytes, identity, 0),
        Err(E::RulesMismatch)
    );
}

#[test]
fn all_truncated_and_checksum_damaged_payloads_or_trailing_data_are_rejected() {
    let receipt = birth(11, 4, b"Fresh", NOW, 0);
    let role = receipt.role();
    let codec = NativeBirthCodec::new(nz(1));
    let bytes = codec.encode(role).unwrap();
    assert_eq!(checksum(b"123456789"), 0xcbf43926);
    for cut in 0..bytes.len() {
        assert!(
            codec.decode(&bytes[..cut], role.identity(), 0).is_err(),
            "cut {cut}"
        );
    }
    for index in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[index] ^= 1;
        assert_eq!(
            codec.decode(&bad, role.identity(), 0),
            Err(E::ChecksumMismatch)
        );
    }
    let mut trailing = bytes.clone();
    trailing.insert(bytes.len() - 4, 0);
    repair_checksum(&mut trailing);
    assert_eq!(
        codec.decode(&trailing, role.identity(), 0),
        Err(E::TrailingData)
    );
    assert_eq!(
        codec.decode(&vec![0; MAX_NATIVE_BIRTH_BYTES + 1], role.identity(), 0),
        Err(E::TooLarge)
    );
}

#[test]
fn recomputed_crc_cannot_make_mutated_skill_item_quest_or_profile_records_canonical() {
    let receipt = birth(0, 1, b"Fresh", NOW, 0);
    let role = receipt.role();
    let codec = NativeBirthCodec::new(nz(1));
    let bytes = codec.encode(role).unwrap();
    // Header ends after canonical name and career. The timestamp is the only
    // creation input not supplied externally; never assume CRC is authentication.
    let header_len = 51 + 2 * role.identity().name.raw().len();
    for at in header_len + 8..bytes.len() - 4 {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        repair_checksum(&mut changed);
        assert_eq!(
            codec.decode(&changed, role.identity(), 0),
            Err(E::NonCanonicalPayload),
            "body byte {at}"
        );
    }
    let mut bad_revision = bytes.clone();
    bad_revision[38] = 1;
    repair_checksum(&mut bad_revision);
    assert_eq!(
        codec.decode(&bad_revision, role.identity(), 0),
        Err(E::NotFreshBirth)
    );
    let mut bad_version = bytes.clone();
    bad_version[4] = 2;
    repair_checksum(&mut bad_version);
    assert_eq!(
        codec.decode(&bad_version, role.identity(), 0),
        Err(E::UnsupportedVersion)
    );
    let mut bad_generation = bytes.clone();
    bad_generation[6] = 2;
    repair_checksum(&mut bad_generation);
    assert_eq!(
        codec.decode(&bad_generation, role.identity(), 0),
        Err(E::RulesMismatch)
    );
    let mut bad_clock = bytes.clone();
    bad_clock[header_len..header_len + 8].copy_from_slice(&(-1_i64).to_le_bytes());
    repair_checksum(&mut bad_clock);
    assert_eq!(
        codec.decode(&bad_clock, role.identity(), 0),
        Err(E::NonCanonicalPayload)
    );
}

#[test]
fn wallet_is_account_authority_not_a_role_payload_and_scope_is_ascii_exact() {
    let a = birth(11, 4, b" Ab ", NOW, 0);
    let b = birth(11, 4, b" Ab ", NOW, i32::MAX);
    assert_eq!(a.role(), b.role());
    assert_ne!(a.account().wallet(), b.account().wallet());
    let codec = NativeBirthCodec::new(nz(1));
    let bytes = codec.encode(a.role()).unwrap();
    assert_eq!(codec.encode(b.role()).unwrap(), bytes);
    let decoded = codec.decode(&bytes, a.role().identity(), 0).unwrap();
    assert_eq!(decoded.identity().name.raw(), " Ab ");
    assert_eq!(decoded.identity().name.comparison_key(), " AB ");
    assert_eq!(decoded.profile().gold(), 0);
}

#[test]
fn legacy_codec_bytes_stay_identical_and_formats_are_mutually_rejected() {
    let rules = InventoryRules::new(2, [(ItemId::new(1).unwrap(), 5)]).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = SnapshotCodec::new(nz(1), &rules, &quests);
    let old = VersionedCharacter {
        state: Character::new(CharacterId::new(1).unwrap(), owner(1), "Legacy".into()).unwrap(),
        revision: 0,
    };
    let previous = codec.encode(&old).unwrap();
    let receipt = birth(0, 0, b"Fresh", NOW, 0);
    let native = NativeBirthCodec::new(nz(1));
    let bytes = native.encode(receipt.role()).unwrap();
    assert!(
        native
            .decode(&previous, receipt.role().identity(), 0)
            .is_err()
    );
    assert!(codec.decode(&bytes).is_err());
    assert_eq!(codec.encode(&old).unwrap(), previous);
    assert_eq!(codec.decode(&previous).unwrap(), old);
}

#[test]
fn actual_tutorial_completion_rejects_any_birth_encoding() {
    use dof100_domain::native_tutorial::ordinary_tutorial;
    use dof100_storage::memory_native_birth::MemoryTutorialStart;
    let store = MemoryNativeBirthRepository::new_synthetic(SyntheticBirthRealm {
        realm: realm(1),
        world_revision: 8,
        next_id: 100,
        configured_max: 50,
        accounts: vec![SyntheticBirthAccount {
            owner: owner(1),
            roster_revision: 10,
            wallet: Some(SyntheticCeraSeed {
                amount: 10,
                revision: 1,
            }),
        }],
    })
    .unwrap();
    let req = NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: 8,
        expected_account_revision: 10,
        name: NativeAsciiRoleName::new(b"Ready").unwrap(),
        job: 0,
        raw_branch: 0,
    };
    let before = store.observe_account(realm(1), owner(1)).unwrap();
    let candidate = store.plan_birth(owner(1), &req, NOW).unwrap();
    let codec = NativeBirthCodec::new(nz(1));
    let prepared = codec.prepare_uncommitted(&candidate).unwrap();
    let receipt = store
        .commit_birth(owner(1), &candidate, before.wallet())
        .unwrap();
    assert_eq!(codec.encode(receipt.role()).unwrap(), prepared);
    let id = receipt.role().identity().id;
    let mut session = store
        .start_tutorial(
            owner(1),
            MemoryTutorialStart {
                realm: realm(1),
                character: id,
                expected_role_revision: 0,
                run: nz(1),
                dungeon: ordinary_tutorial(0).unwrap().dungeon,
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
        .find(|row| row.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
    store.commit_tutorial(realm(1), owner(1), &session).unwrap();
    let changed = store.load_role(realm(1), owner(1), id).unwrap();
    assert!(changed.tutorial_finished());
    assert_eq!(changed.revision(), 1);
    assert_eq!(codec.encode(&changed), Err(E::NotFreshBirth));
}
