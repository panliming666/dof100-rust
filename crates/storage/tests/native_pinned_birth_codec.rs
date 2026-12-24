use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRosterError, NativeRosterRequest,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::{NativePinnedRosterError, NativePinnedRosterRequest},
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthError, MemoryNativeBirthRepository, NativePinnedBirthReceipt,
        SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_birth_codec::{MAX_NATIVE_BIRTH_BYTES, NativeBirthCodec, NativeBirthCodecError as B},
    native_pinned_birth_codec::{NativePinnedBirthCodec, NativePinnedBirthCodecError as E},
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(v: u64) -> NonZeroU64 {
    NonZeroU64::new(v).unwrap()
}
fn realm(v: u64) -> NativeRealmKey {
    NativeRealmKey::new(nz(v))
}
fn owner(v: u64) -> AccountId {
    AccountId::new(v).unwrap()
}
fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}
fn genesis(cera: i32) -> SyntheticBirthRealm {
    SyntheticBirthRealm {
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
    }
}
fn request(
    store: &MemoryNativeBirthRepository,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedRosterRequest {
    let observed = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.into(),
        owner: owner(1),
        expected_world_revision: observed.world_revision(),
        expected_account_revision: observed.roster_revision(),
        name: name(raw),
        job,
        raw_branch: branch,
    }
}
fn birth(raw: &[u8], job: u8, branch: u8, wallet: i32) -> NativePinnedBirthReceipt {
    let store =
        MemoryNativeBirthRepository::new_pinned_synthetic(genesis(wallet), PROFILE).unwrap();
    let req = request(&store, raw, job, branch);
    let observed = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    let receipt = store
        .commit_pinned_birth(owner(1), &candidate, observed.wallet())
        .unwrap();
    assert_eq!(
        store
            .load_pinned_role(realm(1), PROFILE, owner(1), receipt.role().identity().id)
            .unwrap(),
        *receipt.role()
    );
    receipt
}
fn codec() -> NativePinnedBirthCodec {
    NativePinnedBirthCodec::new(nz(1), PROFILE).unwrap()
}
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(!0_u32, |acc, &byte| {
        let mut n = acc ^ u32::from(byte);
        for _ in 0..8 {
            n = (n >> 1) ^ if n & 1 != 0 { 0xedb88320 } else { 0 };
        }
        n
    }) ^ !0_u32
}
fn repair_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = checksum(&bytes[..end]).to_le_bytes();
    bytes[end..].copy_from_slice(&crc);
}
fn prefix_len() -> usize {
    14 + 1 + PROFILE.len() + 32
}
fn header_len(raw: &[u8]) -> usize {
    let n = name(raw);
    prefix_len()
        + 32
        + 1
        + 1
        + raw.len()
        + 1
        + n.decoded().len()
        + 1
        + n.comparison_key().len() * 4
        + 2
}

#[test]
fn actual_all_77_and_two_aliases_encode_and_validate_full_pinned_births() {
    let codec = codec();
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut total = 0;
    let mut skills = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let receipt = birth(CJK, job as u8, branch, 10);
            let role = receipt.role();
            let bytes = codec.encode(role).unwrap();
            assert_eq!(&bytes[..4], b"NPB1");
            assert_eq!(u16::from_le_bytes(bytes[4..6].try_into().unwrap()), 1);
            assert_eq!(u64::from_le_bytes(bytes[6..14].try_into().unwrap()), 1);
            let decoded = codec.decode(&bytes, role.identity(), 0).unwrap();
            assert_eq!(decoded.identity(), role.identity());
            assert_eq!(decoded.name_profile().id(), PROFILE);
            assert_eq!(decoded.profile(), role.birth_profile());
            assert_eq!(decoded.items(), role.items());
            assert_eq!(decoded.revision(), 0);
            assert!(decoded.raw_accepted_quests().is_empty());
            assert!(decoded.raw_completed_quests().is_empty());
            assert_eq!(codec.encode(role).unwrap(), bytes);
            total += 1;
            skills += decoded.profile().career().skills().len();
        }
    }
    assert_eq!((total, skills), (77, 970));
    for job in [9, 10] {
        let receipt = birth(NON_BMP, job, 1, 0);
        let role = receipt.role();
        assert_eq!(
            codec
                .decode(&codec.encode(role).unwrap(), role.identity(), 0)
                .unwrap()
                .identity()
                .birth_career
                .branch(),
            0
        );
    }
}

#[test]
fn actual_cjk_supplementary_and_case_key_preserve_raw_bytes_and_exact_profile() {
    let codec = codec();
    for (raw, scalars) in [
        (CJK, &[0x89d2, 0x8272, 0x7532][..]),
        (NON_BMP, &[0x20000][..]),
        (b" Ab ".as_slice(), &[32, 65, 98, 32][..]),
    ] {
        let receipt = birth(raw, 11, 4, 0);
        let role = receipt.role();
        let bytes = codec.encode(role).unwrap();
        let decoded = codec.decode(&bytes, role.identity(), 0).unwrap();
        assert_eq!(decoded.identity().name.raw(), raw);
        assert_eq!(
            decoded
                .identity()
                .name
                .decoded()
                .chars()
                .map(u32::from)
                .collect::<Vec<_>>(),
            scalars
        );
        assert_eq!(
            decoded.identity().name.comparison_key(),
            name(raw).comparison_key()
        );
        assert_eq!(&bytes[15..15 + PROFILE.len()], PROFILE.as_bytes());
        let hash = PROFILE.rsplit_once(':').unwrap().1;
        let expected: Vec<_> = (0..32)
            .map(|i| u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        assert_eq!(
            &bytes[15 + PROFILE.len()..prefix_len()],
            expected.as_slice()
        );
    }
    let a = birth(NON_BMP, 11, 4, 0);
    let b = birth(NON_BMP, 11, 4, i32::MAX);
    assert_eq!(
        codec.encode(a.role()).unwrap(),
        codec.encode(b.role()).unwrap()
    );
    assert_ne!(a.account().wallet(), b.account().wallet());
}

#[test]
fn scope_name_profile_and_revision_mismatch_rejects_even_if_key_matches() {
    let codec = codec();
    let receipt = birth(b"AbC", 0, 1, 0);
    let identity = receipt.role().identity();
    let bytes = codec.encode(receipt.role()).unwrap();
    let mut wrong = identity.clone();
    wrong.name = name(b"aBc");
    assert!(wrong.name.ordinal_ignore_case_eq(&identity.name));
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    wrong = identity.clone();
    wrong.realm = realm(2);
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    wrong = identity.clone();
    wrong.owner = owner(2);
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    wrong = identity.clone();
    wrong.id = CharacterId::new(101).unwrap();
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    wrong = identity.clone();
    wrong.slot = 1;
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    wrong = identity.clone();
    wrong.birth_career = NativeBirthCareer::from_raw_creation(11, 4).unwrap();
    assert_eq!(
        codec.decode(&bytes, &wrong, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    assert_eq!(
        codec.decode(&bytes, identity, 1),
        Err(E::Codec(B::NotFreshBirth))
    );
    assert_eq!(
        NativePinnedBirthCodec::new(nz(2), PROFILE)
            .unwrap()
            .decode(&bytes, identity, 0),
        Err(E::Codec(B::RulesMismatch))
    );
    assert!(matches!(
        NativePinnedBirthCodec::new(nz(1), "unverified"),
        Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
    ));
}

#[test]
fn uncommitted_candidate_prepares_bytes_but_stale_cannot_commit_or_inherit_authority() {
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(genesis(0), PROFILE).unwrap();
    let req = request(&store, CJK, 0, 1);
    let proof = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap()
        .wallet();
    let first = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    let stale = store
        .plan_pinned_birth(owner(1), &request(&store, NON_BMP, 11, 4), NOW)
        .unwrap();
    let codec = codec();
    let first_bytes = codec.prepare_uncommitted(&first).unwrap();
    let stale_bytes = codec.prepare_uncommitted(&stale).unwrap();
    assert!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap()
            .roster()
            .is_empty()
    );
    let receipt = store.commit_pinned_birth(owner(1), &first, proof).unwrap();
    assert_eq!(codec.encode(receipt.role()).unwrap(), first_bytes);
    assert_eq!(
        codec.decode(&stale_bytes, receipt.role().identity(), 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    assert_eq!(
        store.commit_pinned_birth(owner(1), &stale, proof),
        Err(MemoryNativeBirthError::PinnedCandidate(
            NativePinnedBirthCandidateError::Roster(NativePinnedRosterError::Roster(
                NativeRosterError::StaleVersion
            ))
        ))
    );
    assert_eq!(
        store
            .observe_pinned_account(realm(1), PROFILE, owner(1))
            .unwrap()
            .roster()
            .len(),
        1
    );
}

#[test]
fn crc_recomputed_mutations_cannot_change_profile_raw_key_or_complete_body() {
    let codec = codec();
    let receipt = birth(NON_BMP, 11, 4, 0);
    let identity = receipt.role().identity();
    let bytes = codec.encode(receipt.role()).unwrap();
    for cut in 0..bytes.len() {
        assert!(codec.decode(&bytes[..cut], identity, 0).is_err());
    }
    for at in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert_eq!(
            codec.decode(&bad, identity, 0),
            Err(E::Codec(B::ChecksumMismatch))
        );
    }
    for at in 14..prefix_len() {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        repair_crc(&mut bad);
        assert_eq!(codec.decode(&bad, identity, 0), Err(E::ProfileMismatch));
    }
    let h = header_len(NON_BMP);
    let raw_start = prefix_len() + 32 + 1 + 1;
    let mut alias = bytes.clone();
    alias[raw_start] = 0x80;
    repair_crc(&mut alias);
    assert_eq!(
        codec.decode(&alias, identity, 0),
        Err(E::Codec(B::IdentityMismatch))
    );
    assert!(NativeEncodedRoleName::new(identity.name.profile(), &[0x80]).is_err());
    // Header exact spelling, decoded UTF-8 and scalar-key bytes all checked.
    for at in prefix_len() + 32..h {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        repair_crc(&mut bad);
        assert_eq!(
            codec.decode(&bad, identity, 0),
            Err(E::Codec(B::IdentityMismatch))
        );
    }
    let mut revision = bytes.clone();
    revision[prefix_len() + 24] = 1;
    repair_crc(&mut revision);
    assert_eq!(
        codec.decode(&revision, identity, 0),
        Err(E::Codec(B::NotFreshBirth))
    );
    let mut bad_clock = bytes.clone();
    bad_clock[h..h + 8].copy_from_slice(&(-1_i64).to_le_bytes());
    repair_crc(&mut bad_clock);
    assert_eq!(
        codec.decode(&bad_clock, identity, 0),
        Err(E::Codec(B::NonCanonicalPayload))
    );
    for at in h + 8..bytes.len() - 4 {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        repair_crc(&mut bad);
        assert_eq!(
            codec.decode(&bad, identity, 0),
            Err(E::Codec(B::NonCanonicalPayload))
        );
    }
    let mut trailing = bytes.clone();
    trailing.insert(bytes.len() - 4, 0);
    repair_crc(&mut trailing);
    assert_eq!(
        codec.decode(&trailing, identity, 0),
        Err(E::Codec(B::TrailingData))
    );
    assert_eq!(
        codec.decode(&vec![0; MAX_NATIVE_BIRTH_BYTES + 1], identity, 0),
        Err(E::Codec(B::TooLarge))
    );
}

#[test]
fn ascii_nrb1_and_pinned_npb1_are_separate_formats_with_same_exact_birth_body() {
    let ascii_store = MemoryNativeBirthRepository::new_synthetic(genesis(0)).unwrap();
    let req = NativeRosterRequest {
        realm: realm(1),
        owner: owner(1),
        expected_world_revision: 8,
        expected_account_revision: 10,
        name: NativeAsciiRoleName::new(b"Fresh").unwrap(),
        job: 0,
        raw_branch: 1,
    };
    let proof = ascii_store
        .observe_account(realm(1), owner(1))
        .unwrap()
        .wallet();
    let candidate = ascii_store.plan_birth(owner(1), &req, NOW).unwrap();
    let old = ascii_store
        .commit_birth(owner(1), &candidate, proof)
        .unwrap();
    let old_codec = NativeBirthCodec::new(nz(1));
    let nrb = old_codec.encode(old.role()).unwrap();
    let pinned = birth(b"Fresh", 0, 1, 0);
    let pinned_codec = codec();
    let npb = pinned_codec.encode(pinned.role()).unwrap();
    assert_eq!(&nrb[..4], b"NRB1");
    assert_eq!(&npb[..4], b"NPB1");
    assert_eq!(
        &nrb[51 + 2 * 5..nrb.len() - 4],
        &npb[header_len(b"Fresh")..npb.len() - 4]
    );
    assert_eq!(
        old_codec.decode(&npb, old.role().identity(), 0),
        Err(B::InvalidMagic)
    );
    assert_eq!(
        pinned_codec.decode(&nrb, pinned.role().identity(), 0),
        Err(E::Codec(B::InvalidMagic))
    );
    assert_eq!(old_codec.encode(old.role()).unwrap(), nrb);
}

#[test]
fn actual_pinned_live_tutorial_completion_cannot_encode_birth_payload() {
    use dof100_domain::native_tutorial::ordinary_tutorial;
    use dof100_storage::memory_native_birth::MemoryPinnedTutorialStart;

    let store = MemoryNativeBirthRepository::new_pinned_synthetic(genesis(10), PROFILE).unwrap();
    let req = request(&store, NON_BMP, 0, 0);
    let observed = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let candidate = store.plan_pinned_birth(owner(1), &req, NOW).unwrap();
    let receipt = store
        .commit_pinned_birth(owner(1), &candidate, observed.wallet())
        .unwrap();
    let codec = codec();
    let before = receipt.role();
    let initial = codec.encode(before).unwrap();
    let id = before.identity().id;
    let mut session = store
        .start_pinned_tutorial(
            owner(1),
            MemoryPinnedTutorialStart {
                realm: realm(1),
                profile_id: PROFILE.to_owned(),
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
    store
        .commit_pinned_tutorial(realm(1), PROFILE, owner(1), &session)
        .unwrap();
    let changed = store
        .load_pinned_role(realm(1), PROFILE, owner(1), id)
        .unwrap();
    assert!(changed.tutorial_finished());
    assert_eq!(changed.revision(), 1);
    assert_eq!(changed.birth_profile(), before.birth_profile());
    assert_eq!(codec.encode(&changed), Err(E::Codec(B::NotFreshBirth)));
    assert_eq!(
        codec.decode(&initial, changed.identity(), changed.revision()),
        Err(E::Codec(B::NotFreshBirth))
    );
}
