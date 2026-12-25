use dof100_domain::{
    AccountId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, NativePinnedCommittedRoleRecord, SyntheticBirthAccount,
        SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_pinned_birth_codec::NativePinnedBirthCodec,
    native_pinned_job9_tutorial_codec::{
        MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES, NativePinnedJob9TutorialCodec,
        NativePinnedJob9TutorialCodecError as E, NativePinnedJob9TutorialEvent as Event,
        NativePinnedJob9TutorialTransitionError as T, TrustedJob9TutorialLoad,
        ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::{NativePinnedLiveCodec, NativePinnedLiveSelection},
    native_pinned_skill_codec::NativePinnedSkillCodec,
};
use std::num::NonZeroU64;

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(1))
}

fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}

fn codec() -> NativePinnedJob9TutorialCodec {
    NativePinnedJob9TutorialCodec::new(nz(1), PROFILE).unwrap()
}

fn repo() -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner: owner(),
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

fn committed_birth(
    store: &MemoryNativeBirthRepository,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedCommittedRoleRecord {
    let before = store
        .observe_pinned_account(realm(), PROFILE, owner())
        .unwrap();
    let request = NativePinnedRosterRequest {
        realm: realm(),
        profile_id: PROFILE.into(),
        owner: owner(),
        expected_world_revision: before.world_revision(),
        expected_account_revision: before.roster_revision(),
        name: NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw)
            .unwrap(),
        job,
        raw_branch: branch,
    };
    let candidate = store.plan_pinned_birth(owner(), &request, NOW).unwrap();
    let prepared = codec().prepare_uncommitted_birth(&candidate);
    let role = store
        .commit_pinned_birth(owner(), &candidate, before.wallet())
        .unwrap()
        .role()
        .clone();
    if job == 9 {
        let prepared = prepared.unwrap();
        assert_eq!(codec().encode_fresh(&role).unwrap(), prepared.live_bytes());
        assert_eq!(
            NativePinnedBirthCodec::new(nz(1), PROFILE)
                .unwrap()
                .encode(&role)
                .unwrap(),
            prepared.birth_bytes()
        );
    } else {
        assert_eq!(prepared, Err(E::UnsupportedState));
    }
    role
}

fn selection(payload: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: payload.identity().realm,
        owner: payload.identity().owner,
        character: payload.identity().id,
        expected_role_revision: payload.revision(),
    }
}

fn scope(payload: &ValidatedNativePinnedJob9TutorialPayload) -> NativeJob9TutorialScope {
    NativeJob9TutorialScope {
        realm: payload.identity().realm,
        owner: payload.identity().owner,
        character: payload.identity().id,
        run: nz(7),
    }
}

fn death(payload: &ValidatedNativePinnedJob9TutorialPayload, map: u32, actor: u16) -> Event {
    Event::Death(TrustedJob9TutorialDeath {
        scope: scope(payload),
        expected_revision: payload.ledger().unwrap().revision(),
        map,
        actor,
    })
}

fn loaded(payload: &ValidatedNativePinnedJob9TutorialPayload, map: u32, x: u8, y: u8) -> Event {
    Event::Loaded(TrustedJob9TutorialLoad {
        scope: scope(payload),
        expected_revision: payload.ledger().unwrap().revision(),
        map,
        x,
        y,
    })
}

fn initial(
    codec: &NativePinnedJob9TutorialCodec,
    role: &NativePinnedCommittedRoleRecord,
) -> ValidatedNativePinnedJob9TutorialPayload {
    let initial_bytes = codec.encode_fresh(role).unwrap();
    codec.decode(&initial_bytes, role.identity(), 0).unwrap()
}

fn started(
    codec: &NativePinnedJob9TutorialCodec,
    payload: &ValidatedNativePinnedJob9TutorialPayload,
) -> ValidatedNativePinnedJob9TutorialPayload {
    let event = Event::Start(scope(payload));
    let pending = codec
        .plan_event(payload, selection(payload), event)
        .unwrap();
    codec
        .revalidate_event(payload, selection(payload), event, &pending)
        .unwrap();
    assert_eq!(pending.after().revision(), 1);
    assert_eq!(pending.after().ledger().unwrap().revision(), 0);
    assert!(pending.changes_state());
    assert_eq!(pending.progression(), None);
    assert_eq!(pending.completion(), None);
    pending.after().clone()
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
fn exact_actual_birth_anchor_then_pure_16_kill_current_role_trace() {
    for raw in [CJK, NON_BMP] {
        let store = repo();
        let role = committed_birth(&store, raw, 9, 1);
        let codec = codec();
        let initial = initial(&codec, &role);
        let old_birth = initial.birth_bytes().to_vec();
        assert_eq!(initial.current_skills(), role.current_skills());
        assert_eq!(initial.live_progression(), OriginalLevelXp::level_one());
        assert_eq!(initial.ledger(), None);
        let mut p = started(&codec, &initial);
        let route = ordinary_tutorial(9).unwrap();
        let mut kills = 0;
        let mut first_pending = None;
        for room in route.rooms {
            let event = loaded(&p, room.map, room.x, room.y);
            let pending = codec.plan_event(&p, selection(&p), event).unwrap();
            codec
                .revalidate_event(&p, selection(&p), event, &pending)
                .unwrap();
            assert!(pending.changes_state());
            assert_eq!(pending.progression(), None);
            assert_eq!(pending.completion(), None);
            p = codec
                .decode(
                    pending.after_bytes(),
                    role.identity(),
                    pending.after().revision(),
                )
                .unwrap();
            for &actor in room.enemies {
                let event = death(&p, room.map, actor);
                let pending = codec.plan_event(&p, selection(&p), event).unwrap();
                codec
                    .revalidate_event(&p, selection(&p), event, &pending)
                    .unwrap();
                if first_pending.is_none() {
                    first_pending = Some(pending.clone());
                }
                kills += 1;
                let level = if kills < 13 { 1 } else { 2 };
                let progress = pending.progression().unwrap();
                assert_eq!(progress.applied_character_exp, 78);
                assert_eq!(progress.after.total_exp(), kills * 78);
                assert_eq!(progress.after.level(), level);
                assert_eq!(
                    progress.after.natural_points().sp,
                    if level == 1 { 0 } else { 30 }
                );
                assert_eq!(pending.completion().is_some(), kills == 16);
                if kills == 13 {
                    assert_eq!(progress.before.total_exp(), 936);
                    assert_eq!(progress.before.level(), 1);
                    assert_eq!(progress.after.total_exp(), 1014);
                    assert_eq!(progress.natural_points_increase.sp, 30);
                }
                p = codec
                    .decode(
                        pending.after_bytes(),
                        role.identity(),
                        pending.after().revision(),
                    )
                    .unwrap();
                assert_eq!(&p, pending.after());
                assert_eq!(p.birth_bytes(), old_birth.as_slice());
                assert_eq!(p.live_starter(), role.live_starter());
                assert_eq!(p.current_skills(), role.current_skills());
                assert_eq!(p.current_skill_paid_sp(), 0);
                assert_eq!(p.tutorial_finished(), kills == 16);
                assert_eq!(p.revision(), p.ledger().unwrap().revision() + 1);
                assert!(p.raw_accepted_quests().is_empty());
                assert!(p.raw_completed_quests().is_empty());
                // Current-room actor repeated under current versions: no
                // new XP, marker, version or byte change even on final actor.
                let repeated = codec
                    .plan_event(&p, selection(&p), death(&p, room.map, actor))
                    .unwrap();
                assert!(!repeated.changes_state());
                assert_eq!(repeated.progression(), None);
                assert_eq!(repeated.completion(), None);
                assert_eq!(repeated.before_bytes(), repeated.after_bytes());
            }
        }
        assert_eq!(kills, 16);
        assert_eq!(p.revision(), 24);
        assert_eq!(p.ledger().unwrap().revision(), 23);
        assert_eq!(p.live_progression().total_exp(), 1248);
        assert!(p.tutorial_finished());
        // The validated final role cannot use the old pre-tutorial NPL1
        // projection, even if its own checksum and outer checksum are valid.
        let final_replay = codec
            .plan_event(&p, selection(&p), death(&p, 61013, 401))
            .unwrap();
        let mut tampered = final_replay.after_bytes()[..83].to_vec();
        let old_projection = NativePinnedLiveCodec::new(nz(1), PROFILE)
            .unwrap()
            .encode(&role)
            .unwrap();
        tampered[32..36].copy_from_slice(&(old_projection.len() as u32).to_le_bytes());
        tampered.extend_from_slice(&old_projection);
        tampered.extend_from_slice(&[0; 4]);
        repair_crc(&mut tampered);
        assert!(codec.decode(&tampered, p.identity(), p.revision()).is_err());
        let floor = codec
            .plan_c475_after_complete(&p, selection(&p), scope(&p), 23)
            .unwrap();
        assert_eq!(floor.applied_character_exp, 0);
        assert_eq!(floor.before, floor.after);
        assert_eq!(floor.after.total_exp(), 1248);
        let old = first_pending.unwrap();
        assert_eq!(
            codec.revalidate_event(&p, old.selection(), old.event(), &old),
            Err(T::StaleRole)
        );
        // Actual Memory role was NOT mutated by any pure plan.
        assert_eq!(
            store
                .load_pinned_role(realm(), PROFILE, owner(), role.identity().id)
                .unwrap(),
            role
        );
    }
}

#[test]
fn scope_stale_start_and_invalid_event_are_not_authority() {
    let store = repo();
    let role = committed_birth(&store, CJK, 9, 0);
    let codec = codec();
    let p = initial(&codec, &role);
    let s = scope(&p);
    let mut foreign = s;
    foreign.owner = AccountId::new(2).unwrap();
    assert_eq!(
        codec.plan_event(&p, selection(&p), Event::Start(foreign)),
        Err(T::WrongScope)
    );
    let p = started(&codec, &p);
    assert_eq!(
        codec.plan_event(&p, selection(&p), Event::Start(s)),
        Err(T::AlreadyStarted)
    );
    assert!(
        codec
            .plan_event(&p, selection(&p), loaded(&p, 61008, 1, 0))
            .is_err()
    );
    let first = codec
        .plan_event(&p, selection(&p), loaded(&p, 61007, 0, 0))
        .unwrap();
    let p = first.after();
    let next = codec
        .plan_event(p, selection(p), loaded(p, 61008, 1, 0))
        .unwrap();
    let p = next.after();
    let event = death(p, 61008, 401);
    let one = codec.plan_event(p, selection(p), event).unwrap();
    let after = one.after();
    assert!(codec.plan_event(after, selection(after), event).is_err());
    assert_eq!(
        codec.revalidate_event(after, selection(after), death(after, 61008, 402), &one),
        Err(T::RequestMismatch)
    );
    assert!(
        codec
            .plan_event(after, selection(after), death(after, 61009, 401))
            .is_err()
    );
    assert!(
        codec
            .plan_event(after, selection(after), death(after, 61008, 403))
            .is_err()
    );
    assert!(
        codec
            .plan_c475_after_complete(after, selection(after), s, 3)
            .is_err()
    );
}

#[test]
fn crc_recomputed_header_ledger_scope_xp_and_projection_tampering_rejects() {
    let store = repo();
    let role = committed_birth(&store, CJK, 9, 0);
    let codec = codec();
    let initial = initial(&codec, &role);
    let p = started(&codec, &initial);
    let next = codec
        .plan_event(&p, selection(&p), loaded(&p, 61007, 0, 0))
        .unwrap();
    let p = next.after();
    let next = codec
        .plan_event(p, selection(p), loaded(p, 61008, 1, 0))
        .unwrap();
    let p = next.after();
    let one = codec
        .plan_event(p, selection(p), death(p, 61008, 401))
        .unwrap();
    let bytes = one.after_bytes();
    let p = one.after();
    assert_eq!(&bytes[..4], b"NPT1");
    assert_eq!(bytes[31], 1);
    assert_eq!(&bytes[36..40], b"J9T1");
    // Mutation offsets: magic, version, generation, full revision, level,
    // XP, tag, length, J9T1 scope, cursor, mask, local version, inner magic.
    for index in [0, 4, 6, 14, 22, 23, 31, 32, 40, 48, 56, 72, 73, 75, 83] {
        let mut bad = bytes.to_vec();
        bad[index] ^= 0x80;
        repair_crc(&mut bad);
        assert!(
            codec.decode(&bad, p.identity(), p.revision()).is_err(),
            "offset {index}"
        );
    }
    let mut bad = bytes.to_vec();
    *bad.last_mut().unwrap() ^= 1;
    assert_eq!(
        codec.decode(&bad, p.identity(), p.revision()),
        Err(E::ChecksumMismatch)
    );
    for end in 0..bytes.len() {
        assert!(
            codec
                .decode(&bytes[..end], p.identity(), p.revision())
                .is_err()
        );
    }
    let mut bad = bytes.to_vec();
    bad.insert(bad.len() - 4, 0);
    repair_crc(&mut bad);
    assert_eq!(
        codec.decode(&bad, p.identity(), p.revision()),
        Err(E::TrailingData)
    );
    assert_eq!(
        codec.decode(
            &vec![0; MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES + 1],
            p.identity(),
            p.revision()
        ),
        Err(E::TooLarge)
    );
    assert_eq!(
        codec.decode(bytes, p.identity(), p.revision() + 1),
        Err(E::RevisionMismatch)
    );
    let mut foreign = p.identity().clone();
    foreign.owner = AccountId::new(2).unwrap();
    assert!(codec.decode(bytes, &foreign, p.revision()).is_err());
    assert!(
        NativePinnedLiveCodec::new(nz(1), PROFILE)
            .unwrap()
            .decode(bytes, p.identity(), p.revision())
            .is_err()
    );
    assert!(
        NativePinnedSkillCodec::new(nz(1), PROFILE)
            .unwrap()
            .decode(bytes, p.identity(), p.revision())
            .is_err()
    );
    // Run IDs in decoded bytes are data, not provenance: with a valid CRC
    // and nonzero ID, only the independent current run scope may plan events.
    let mut different_run = bytes.to_vec();
    different_run[64..72].copy_from_slice(&9u64.to_le_bytes());
    repair_crc(&mut different_run);
    let other = codec
        .decode(&different_run, p.identity(), p.revision())
        .unwrap();
    assert_eq!(other.ledger().unwrap().scope().run, nz(9));
    assert_eq!(
        codec.plan_event(&other, selection(&other), death(p, 61008, 402)),
        Err(T::WrongScope)
    );
}

#[test]
fn other_career_and_actual_nonfresh_starter_state_cannot_be_encoded_as_npt1() {
    let store = repo();
    let wrong = committed_birth(&store, CJK, 10, 1);
    assert_eq!(codec().encode_fresh(&wrong), Err(E::UnsupportedState));
    let role = committed_birth(&store, NON_BMP, 9, 1);
    let chosen = store
        .select_pinned_starter_role(realm(), PROFILE, owner(), role.identity().id, 0)
        .unwrap();
    let live = chosen.role().live_starter();
    let item = live.instances()[0];
    let moved = store
        .commit_pinned_starter_move(
            realm(),
            PROFILE,
            owner(),
            &chosen,
            StarterMoveRequest {
                scope: live.scope(),
                local_id: item.local_id,
                item: item.item,
                source: item.position,
                target: StarterMoveTarget::EmptyBag(3),
            },
        )
        .unwrap();
    assert_eq!(codec().encode_fresh(moved.role()), Err(E::UnsupportedState));
    let moved_projection = NativePinnedLiveCodec::new(nz(1), PROFILE)
        .unwrap()
        .encode(moved.role())
        .unwrap();
    let mut fake = codec().encode_fresh(&role).unwrap()[..36].to_vec();
    fake[14..22].copy_from_slice(&1u64.to_le_bytes());
    fake[32..36].copy_from_slice(&(moved_projection.len() as u32).to_le_bytes());
    fake.extend_from_slice(&moved_projection);
    fake.extend_from_slice(&[0; 4]);
    repair_crc(&mut fake);
    assert_eq!(
        codec().decode(&fake, role.identity(), 1),
        Err(E::UnsupportedState)
    );
}
