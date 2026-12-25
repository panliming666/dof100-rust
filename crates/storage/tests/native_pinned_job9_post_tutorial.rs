use dof100_domain::{
    AccountId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_tutorial::{TutorialReturn, ordinary_tutorial},
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_job9_post_tutorial::{
        MAX_NATIVE_PINNED_JOB9_POST_TUTORIAL_BYTES, NativePinnedJob9PostTutorialCodec,
        NativePinnedJob9PostTutorialError as E, TrustedJob9TutorialReturn,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(nz(n))
}
fn selection(p: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
    }
}
fn observation(p: &ValidatedNativePinnedJob9TutorialPayload) -> TrustedJob9TutorialReturn {
    let ledger = p.ledger().unwrap();
    TrustedJob9TutorialReturn {
        scope: ledger.scope(),
        expected_role_revision: p.revision(),
        expected_local_revision: ledger.revision(),
        source_dungeon: 10001,
        source_map: 61013,
        destination: TutorialReturn {
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
            direction: 5,
        },
    }
}

fn terminal(
    name: &[u8],
) -> (
    Vec<u8>,
    ValidatedNativePinnedJob9TutorialPayload,
    Vec<u8>,
    ValidatedNativePinnedJob9TutorialPayload,
) {
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(1),
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner: owner(1),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 0,
                    revision: 4,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap();
    let account = store
        .observe_pinned_account(realm(1), PROFILE, owner(1))
        .unwrap();
    let request = NativePinnedRosterRequest {
        realm: realm(1),
        profile_id: PROFILE.into(),
        owner: owner(1),
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            name,
        )
        .unwrap(),
        job: 9,
        raw_branch: 1,
    };
    let proposal = store.plan_pinned_birth(owner(1), &request, NOW).unwrap();
    let role = store
        .commit_pinned_birth(owner(1), &proposal, account.wallet())
        .unwrap()
        .role()
        .clone();
    let codec = NativePinnedJob9TutorialCodec::new(nz(1), PROFILE).unwrap();
    let original = codec.encode_fresh(&role).unwrap();
    let p = codec.decode(&original, role.identity(), 0).unwrap();
    let scope = NativeJob9TutorialScope {
        realm: realm(1),
        owner: owner(1),
        character: role.identity().id,
        run: nz(7),
    };
    let start = codec
        .plan_event(&p, selection(&p), Event::Start(scope))
        .unwrap();
    let mut p = start.after().clone();
    let mut bytes = start.after_bytes().to_vec();
    let mut partial = None;
    for room in ordinary_tutorial(9).unwrap().rooms {
        let loaded = Event::Loaded(TrustedJob9TutorialLoad {
            scope,
            expected_revision: p.ledger().unwrap().revision(),
            map: room.map,
            x: room.x,
            y: room.y,
        });
        let next = codec.plan_event(&p, selection(&p), loaded).unwrap();
        p = next.after().clone();
        bytes = next.after_bytes().to_vec();
        for &actor in room.enemies {
            let event = Event::Death(TrustedJob9TutorialDeath {
                scope,
                expected_revision: p.ledger().unwrap().revision(),
                map: room.map,
                actor,
            });
            let next = codec.plan_event(&p, selection(&p), event).unwrap();
            p = next.after().clone();
            bytes = next.after_bytes().to_vec();
            if p.live_progression().total_exp() == 936 {
                partial = Some((bytes.clone(), p.clone()));
            }
        }
    }
    assert_eq!(
        store
            .load_pinned_role(realm(1), PROFILE, owner(1), role.identity().id)
            .unwrap(),
        role
    );
    let (partial_bytes, partial) = partial.unwrap();
    (bytes, p, partial_bytes, partial)
}
fn repair_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = !bytes[..end].iter().fold(!0u32, |acc, &byte| {
        let mut v = acc ^ u32::from(byte);
        for _ in 0..8 {
            v = (v >> 1) ^ if v & 1 != 0 { 0xedb88320 } else { 0 };
        }
        v
    });
    bytes[end..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn actual_birth_anchor_pure_complete_route_and_unchanged_return_observation() {
    for name in [CJK, NON_BMP] {
        let (terminal, p, _, _) = terminal(name);
        let codec = NativePinnedJob9PostTutorialCodec::new(nz(1), PROFILE).unwrap();
        let observed = observation(&p);
        let snapshot = codec.prepare(&terminal, p.identity(), observed).unwrap();
        assert_eq!(snapshot.identity(), p.identity());
        assert_eq!(snapshot.historic_terminal(), &p);
        assert_eq!(snapshot.historic_bytes(), terminal.as_slice());
        assert_eq!(snapshot.observed_return(), observed);
        let current = snapshot.current();
        assert_eq!(current.revision(), 24);
        assert_eq!(current.progression(), p.live_progression());
        assert_eq!(
            (
                current.progression().level(),
                current.progression().total_exp()
            ),
            (2, 1248)
        );
        assert_eq!(current.progression().natural_points().sp, 30);
        assert_eq!(current.gold(), 0);
        assert_eq!(current.skills(), p.current_skills());
        assert_eq!(current.skills().len(), 22);
        assert_eq!(current.paid_sp(), 0);
        assert_eq!(current.starter(), p.live_starter());
        assert!(current.raw_accepted().is_empty());
        assert!(current.raw_completed().is_empty());
        codec
            .revalidate_current(&terminal, p.identity(), observed, &snapshot)
            .unwrap();
        let bytes = codec.encode(&snapshot).unwrap();
        assert_eq!(
            codec.decode(&bytes, p.identity(), observed).unwrap(),
            snapshot
        );
        assert_eq!(
            codec
                .encode(&codec.prepare(&terminal, p.identity(), observed).unwrap())
                .unwrap(),
            bytes
        );
        let old = NativePinnedJob9TutorialCodec::new(nz(1), PROFILE).unwrap();
        assert!(old.decode(&bytes, p.identity(), 24).is_err());
        assert_eq!(old.decode(&terminal, p.identity(), 24).unwrap(), p);
    }
}

#[test]
fn partial_stale_wrong_return_and_foreign_scope_fail_closed() {
    let (terminal, p, partial_bytes, partial) = terminal(CJK);
    let codec = NativePinnedJob9PostTutorialCodec::new(nz(1), PROFILE).unwrap();
    let observed = observation(&p);
    let good = codec.prepare(&terminal, p.identity(), observed).unwrap();
    assert_eq!(
        codec.prepare(&partial_bytes, partial.identity(), observation(&partial)),
        Err(E::NotComplete)
    );
    assert_eq!(
        codec.revalidate_current(
            &partial_bytes,
            partial.identity(),
            observation(&partial),
            &good
        ),
        Err(E::CurrentChanged)
    );
    let mut wrong = observed;
    wrong.scope.run = nz(8);
    assert_eq!(
        codec.prepare(&terminal, p.identity(), wrong),
        Err(E::WrongScope)
    );
    let mut wrong = observed;
    wrong.scope.owner = owner(2);
    assert_eq!(
        codec.prepare(&terminal, p.identity(), wrong),
        Err(E::WrongScope)
    );
    let mut wrong = observed;
    wrong.scope.realm = realm(2);
    assert_eq!(
        codec.prepare(&terminal, p.identity(), wrong),
        Err(E::WrongScope)
    );
    let mut wrong = observed;
    wrong.expected_local_revision = 22;
    assert_eq!(
        codec.prepare(&terminal, p.identity(), wrong),
        Err(E::StaleRole)
    );
    let mut wrong = observed;
    wrong.expected_role_revision = 23;
    assert!(codec.prepare(&terminal, p.identity(), wrong).is_err());
    for wrong in [
        TrustedJob9TutorialReturn {
            source_map: 61012,
            ..observed
        },
        TrustedJob9TutorialReturn {
            source_dungeon: 7115,
            ..observed
        },
        TrustedJob9TutorialReturn {
            destination: TutorialReturn {
                area: 1,
                ..observed.destination
            },
            ..observed
        },
        TrustedJob9TutorialReturn {
            destination: TutorialReturn {
                x: 450,
                y: 234,
                ..observed.destination
            },
            ..observed
        },
        TrustedJob9TutorialReturn {
            destination: TutorialReturn {
                direction: 4,
                ..observed.destination
            },
            ..observed
        },
    ] {
        assert_eq!(
            codec.prepare(&terminal, p.identity(), wrong),
            Err(E::WrongReturn)
        );
    }
}

#[test]
fn canonical_snapshot_explicit_live_fields_and_historical_witness_tamper_reject() {
    let (terminal, p, _, _) = terminal(CJK);
    let codec = NativePinnedJob9PostTutorialCodec::new(nz(1), PROFILE).unwrap();
    let observed = observation(&p);
    let bytes = codec
        .encode(&codec.prepare(&terminal, p.identity(), observed).unwrap())
        .unwrap();
    assert_eq!(&bytes[..4], b"NPT2");
    let history_len = u32::from_le_bytes(bytes[22..26].try_into().unwrap()) as usize;
    assert_eq!(&bytes[26..26 + history_len], terminal.as_slice());
    let obs = 26 + history_len;
    let current = obs + 56; // five u64 scope/local; dungeon/map; TownReturn.
    assert_eq!(bytes[current], 2);
    assert_eq!(
        u64::from_le_bytes(bytes[current + 1..current + 9].try_into().unwrap()),
        1248
    );
    assert_eq!(&bytes[current + 9..current + 13], &[0; 4]);
    assert_eq!(bytes[current + 15], 22);
    let assets = current + 16 + 22 * 4;
    assert_eq!(bytes[assets + 16], 6);
    // Mutate both historical and current encoded fields, and recalculate
    // outer CRC: canonical verification still rejects all mismatches.
    for offset in [
        0,
        4,
        6,
        14,
        22,
        26,
        obs,
        obs + 24,
        obs + 40,
        obs + 48,
        current,
        current + 1,
        current + 9,
        current + 13,
        current + 15,
        current + 16,
        assets,
        assets + 8,
        assets + 16,
        assets + 17,
        assets + 25,
        bytes.len() - 5,
    ] {
        let mut bad = bytes.clone();
        bad[offset] ^= 0x80;
        repair_crc(&mut bad);
        assert!(
            codec.decode(&bad, p.identity(), observed).is_err(),
            "offset {offset}"
        );
    }
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert_eq!(
        codec.decode(&bad, p.identity(), observed),
        Err(E::ChecksumMismatch)
    );
    let mut bad = bytes.clone();
    bad.insert(bad.len() - 4, 0);
    repair_crc(&mut bad);
    assert_eq!(
        codec.decode(&bad, p.identity(), observed),
        Err(E::NonCanonicalPayload)
    );
    assert_eq!(
        codec.decode(
            &vec![0; MAX_NATIVE_PINNED_JOB9_POST_TUTORIAL_BYTES + 1],
            p.identity(),
            observed
        ),
        Err(E::TooLarge)
    );
    for end in 0..bytes.len() {
        assert!(codec.decode(&bytes[..end], p.identity(), observed).is_err());
    }
    let mut different = observed;
    different.scope.run = nz(8);
    assert_eq!(
        codec.decode(&bytes, p.identity(), different),
        Err(E::WrongScope)
    );
}
