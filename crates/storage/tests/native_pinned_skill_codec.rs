use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterRequest,
    native_skill179::{Skill179Direction, Skill179Request, Skill179Scene},
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::{
        NativeTutorialRun, PendingTutorialCompletion, TutorialScope, ordinary_tutorial,
    },
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, MemoryPinnedTutorialStart, NativePinnedMemoryTutorialSession,
        SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
        SyntheticPinnedPostTutorialTownObservation,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_pinned_progression_codec::NativePinnedProgressionCodec,
    native_pinned_skill_codec::{
        MAX_NATIVE_PINNED_SKILL_BYTES, NativePinnedSkillCodec, NativePinnedSkillCodecError as E,
        NativePinnedSkillTransitionError as T, ValidatedNativePinnedSkillPayload,
    },
};
use std::num::NonZeroU64;
const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::MIN)
}
fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}
fn repository() -> MemoryNativeBirthRepository {
    MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm: realm(),
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner: owner(),
                roster_revision: 7,
                wallet: Some(SyntheticCeraSeed {
                    amount: 500,
                    revision: 4,
                }),
            }],
        },
        PROFILE,
    )
    .unwrap()
}
fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}
fn request(store: &MemoryNativeBirthRepository, raw: &[u8], job: u8) -> NativePinnedRosterRequest {
    let a = store
        .observe_pinned_account(realm(), PROFILE, owner())
        .unwrap();
    NativePinnedRosterRequest {
        realm: realm(),
        profile_id: PROFILE.to_owned(),
        owner: owner(),
        expected_world_revision: a.world_revision(),
        expected_account_revision: a.roster_revision(),
        name: name(raw),
        job,
        raw_branch: 0,
    }
}
fn codec() -> NativePinnedSkillCodec {
    NativePinnedSkillCodec::new(NonZeroU64::MIN, PROFILE).unwrap()
}
fn selection(p: &ValidatedNativePinnedSkillPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
    }
}
fn settle(
    store: &MemoryNativeBirthRepository,
    id: CharacterId,
    job: u8,
) -> NativePinnedMemoryTutorialSession<'_> {
    let mut s = store
        .start_pinned_tutorial(
            owner(),
            MemoryPinnedTutorialStart {
                realm: realm(),
                profile_id: PROFILE.to_owned(),
                character: id,
                expected_role_revision: 0,
                run: NonZeroU64::MIN,
                dungeon: ordinary_tutorial(job).unwrap().dungeon,
            },
        )
        .unwrap();
    let first = s.route().rooms[0];
    s.observe_loaded(s.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = s
        .route()
        .rooms
        .iter()
        .find(|r| r.map == s.route().boss_map)
        .unwrap();
    s.observe_loaded(s.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    s.observe_settlement(s.scope(), boss.map, boss.enemies)
        .unwrap();
    s
}
fn pure_run(
    p: &ValidatedNativePinnedSkillPayload,
    run_id: u64,
) -> (TutorialScope, NativeTutorialRun, PendingTutorialCompletion) {
    let profile = p.birth().profile();
    let origin = TutorialScope {
        owner: p.identity().owner,
        character: p.identity().id,
        run: NonZeroU64::new(run_id).unwrap(),
        revision: 0,
    };
    let mut run = NativeTutorialRun::start(
        origin,
        profile,
        ordinary_tutorial(profile.career().job()).unwrap().dungeon,
    )
    .unwrap();
    let first = run.route().rooms[0];
    run.observe_loaded(run.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = run
        .route()
        .rooms
        .iter()
        .find(|r| r.map == run.route().boss_map)
        .unwrap();
    run.observe_loaded(run.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    let proof = run
        .observe_settlement(run.scope(), boss.map, boss.enemies)
        .unwrap();
    (origin, run, proof)
}

fn skill_request(
    p: &ValidatedNativePinnedSkillPayload,
    direction: Skill179Direction,
    count: u8,
) -> Skill179Request {
    let skill = p.live_skill179().unwrap();
    let row = skill.skills().iter().find(|r| r.id == 179);
    Skill179Request {
        scope: skill.scope(),
        scene: Skill179Scene::Town,
        skill: 179,
        direction,
        count,
        expected_rank: row.map_or(0, |r| r.rank),
        expected_slot: row.map(|r| r.slot),
    }
}
fn town(id: CharacterId, revision: u64) -> SyntheticPinnedPostTutorialTownObservation {
    SyntheticPinnedPostTutorialTownObservation {
        realm: realm(),
        profile_id: PROFILE,
        owner: owner(),
        character: id,
        role_revision: revision,
        town: 38,
        area: 0,
        x: 1677,
        y: 222,
        direction: 5,
    }
}
#[test]
fn actual_unicode_memory_buy_and_refund_keeps_complete_original_history_and_exact_bytes() {
    let codec = codec();
    let old = NativePinnedProgressionCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    for (job, raw) in [(0, CJK), (9, NON_BMP), (10, CJK)] {
        let store = repository();
        let c = store
            .plan_pinned_birth(owner(), &request(&store, raw, job), 1766613600)
            .unwrap();
        let prepared = codec.prepare_uncommitted_birth(&c).unwrap();
        let b = store
            .commit_pinned_birth(
                owner(),
                &c,
                store
                    .observe_pinned_account(realm(), PROFILE, owner())
                    .unwrap()
                    .wallet(),
            )
            .unwrap();
        let id = b.role().identity().id;
        assert_eq!(codec.encode(b.role()).unwrap(), prepared.live_bytes());
        let (origin, run, proposal) = pure_run(prepared.payload(), 17);
        let tutor = codec
            .plan_tutorial_completion(
                prepared.payload(),
                selection(prepared.payload()),
                origin,
                &run,
                proposal,
            )
            .unwrap();
        codec
            .revalidate_tutorial_completion(
                prepared.payload(),
                selection(prepared.payload()),
                origin,
                &run,
                proposal,
                &tutor,
            )
            .unwrap();
        let mut session = settle(&store, id, job);
        let actual_tutor = store
            .commit_pinned_tutorial(realm(), PROFILE, owner(), &session)
            .unwrap();
        assert_eq!(
            codec.encode(actual_tutor.role()).unwrap(),
            tutor.after_bytes()
        );
        let level = codec
            .plan_fixed_level2(
                tutor.after(),
                selection(tutor.after()),
                &tutor,
                origin,
                &run,
                proposal,
            )
            .unwrap();
        codec
            .revalidate_fixed_level2(
                tutor.after(),
                selection(tutor.after()),
                &tutor,
                origin,
                &run,
                proposal,
                &level,
            )
            .unwrap();
        let actual_level = store
            .commit_pinned_tutorial_level2(realm(), PROFILE, owner(), &session, &actual_tutor)
            .unwrap();
        assert_eq!(
            codec.encode(actual_level.role()).unwrap(),
            level.after_bytes()
        );
        assert!(old.encode(actual_level.role()).is_ok());
        session.plan_memory_return(&actual_tutor).unwrap();
        let initial = level.after().clone();
        let mut p = initial.clone();
        let floor = if job == 0 { 7 } else { 0 };
        // The original API allows >1 rank per transaction, and refunds to
        // floor must preserve the newer revision even if all rows match birth.
        for (offset, (direction, count, target)) in [
            (Skill179Direction::Learn, 2, floor + 2),
            (Skill179Direction::Learn, 1, floor + 3),
            (Skill179Direction::Refund, 3, floor),
        ]
        .into_iter()
        .enumerate()
        {
            let rev = 2 + offset as u64;
            let observation = town(id, rev);
            let selected = store
                .select_pinned_skill179_role(owner(), &session, &actual_tutor, observation)
                .unwrap();
            let req = skill_request(&p, direction, count);
            let pending = codec.plan_skill179(&p, selection(&p), req).unwrap();
            codec
                .revalidate_skill179(&p, selection(&p), req, &pending)
                .unwrap();
            let result = store
                .commit_pinned_skill179(owner(), &selected, observation, req)
                .unwrap();
            assert_eq!(result.change(), pending.change());
            let bytes = codec.encode(result.role()).unwrap();
            assert_eq!(bytes, pending.after_bytes());
            let q = codec
                .decode(&bytes, result.role().identity(), rev + 1)
                .unwrap();
            assert_eq!(&q, pending.after());
            assert_eq!(q.current_skills(), result.role().current_skills());
            assert_eq!(q.current_skill_paid_sp(), u16::from(target - floor) * 10);
            assert_eq!(
                q.live_skill179().unwrap().scope().revision,
                offset as u64 + 1
            );
            assert_eq!(q.birth_bytes(), prepared.birth_bytes());
            assert_eq!(q.live_starter(), initial.live_starter());
            assert_eq!(
                q.live_progression(),
                OriginalLevelXp::restore(2, 1000).unwrap()
            );
            assert_eq!(
                q.live_skill179()
                    .unwrap()
                    .skills()
                    .iter()
                    .find(|r| r.id == 179)
                    .map_or(0, |r| r.rank),
                target
            );
            assert!(old.encode(result.role()).is_err());
            assert_eq!(
                codec.revalidate_skill179(&q, selection(&p), req, &pending),
                Err(T::StaleRole)
            );
            p = q;
        }
        assert_eq!(p.current_skills(), initial.current_skills());
        assert_eq!(p.current_skill_paid_sp(), 0);
        let selected = store
            .select_pinned_starter_role(realm(), PROFILE, owner(), id, p.revision())
            .unwrap();
        let row = p.live_starter().instances()[0];
        let move_req = StarterMoveRequest {
            scope: p.live_starter().scope(),
            local_id: row.local_id,
            item: row.item,
            source: row.position,
            target: StarterMoveTarget::AutoBag,
        };
        let moved = codec
            .plan_starter_move(&p, selection(&p), move_req)
            .unwrap();
        codec
            .revalidate_starter_move(&p, selection(&p), move_req, &moved)
            .unwrap();
        let actual = store
            .commit_pinned_starter_move(realm(), PROFILE, owner(), &selected, move_req)
            .unwrap();
        assert_eq!(codec.encode(actual.role()).unwrap(), moved.after_bytes());
        assert_eq!(moved.after().live_skill179(), p.live_skill179());
    }
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
fn recheck(data: &mut [u8]) {
    let n = data.len() - 4;
    let crc = crc32(&data[..n]);
    data[n..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn canonical_rank_revision_reachability_and_bounded_large_witness() {
    let store = repository();
    let codec = codec();
    for (job, raw) in [(9, NON_BMP), (0, CJK), (10, CJK)] {
        let c = store
            .plan_pinned_birth(owner(), &request(&store, raw, job), 1766613600)
            .unwrap();
        let prepared = codec.prepare_uncommitted_birth(&c).unwrap();
        let (origin, run, proof) = pure_run(prepared.payload(), 17);
        let tutor = codec
            .plan_tutorial_completion(
                prepared.payload(),
                selection(prepared.payload()),
                origin,
                &run,
                proof,
            )
            .unwrap();
        let level = codec
            .plan_fixed_level2(
                tutor.after(),
                selection(tutor.after()),
                &tutor,
                origin,
                &run,
                proof,
            )
            .unwrap();
        let initial = level.after();
        let floor = initial.live_skill179().unwrap().floor();
        let bytes = level.after_bytes();
        // Construct transport bytes, not a role or mutation. Decoder accepts
        // exactly reachable terminal states and reconstructs canonical rows.
        for n in [0u64, 1, 2, 3, 4, 5, 6, u64::MAX - 2] {
            for delta in 0..=3 {
                let mut candidate = bytes.to_vec();
                candidate[14..22].copy_from_slice(&(2 + n).to_le_bytes());
                candidate[22..30].copy_from_slice(&n.to_le_bytes());
                candidate[30] = floor + delta;
                candidate[31..33].copy_from_slice(&(u16::from(delta) * 10).to_le_bytes());
                recheck(&mut candidate);
                let result = codec.decode(&candidate, initial.identity(), 2 + n);
                if (n == 0 && delta != 0) || (n == 1 && delta == 0) {
                    assert_eq!(result, Err(E::UnsupportedState));
                    continue;
                }
                let p = result.unwrap();
                let state = p.live_skill179().unwrap();
                assert_eq!(state.scope().revision, n);
                assert_eq!(state.paid_sp(), u16::from(delta) * 10);
                assert_eq!(state.available_sp(), 30 - u16::from(delta) * 10);
                assert_eq!(
                    state
                        .skills()
                        .iter()
                        .filter(|r| r.id != 179)
                        .collect::<Vec<_>>(),
                    initial
                        .current_skills()
                        .iter()
                        .filter(|r| r.id != 179)
                        .collect::<Vec<_>>()
                );
                if n == u64::MAX - 2 {
                    let request = skill_request(
                        &p,
                        if delta == 3 {
                            Skill179Direction::Refund
                        } else {
                            Skill179Direction::Learn
                        },
                        1,
                    );
                    assert_eq!(
                        codec.plan_skill179(&p, selection(&p), request),
                        Err(T::RevisionOverflow)
                    );
                }
            }
        }
        assert!(
            store
                .observe_pinned_account(realm(), PROFILE, owner())
                .unwrap()
                .roster()
                .is_empty()
        );
    }
}
#[test]
fn exact_scope_and_corrupt_outer_state_fail_closed() {
    let store = repository();
    let codec = codec();
    let c = store
        .plan_pinned_birth(owner(), &request(&store, NON_BMP, 9), 1766613600)
        .unwrap();
    let prepared = codec.prepare_uncommitted_birth(&c).unwrap();
    let (origin, run, proof) = pure_run(prepared.payload(), 17);
    let tutor = codec
        .plan_tutorial_completion(
            prepared.payload(),
            selection(prepared.payload()),
            origin,
            &run,
            proof,
        )
        .unwrap();
    let level = codec
        .plan_fixed_level2(
            tutor.after(),
            selection(tutor.after()),
            &tutor,
            origin,
            &run,
            proof,
        )
        .unwrap();
    let initial = level.after();
    let req = skill_request(initial, Skill179Direction::Learn, 2);
    let pending = codec
        .plan_skill179(initial, selection(initial), req)
        .unwrap();
    let mut wrong = selection(initial);
    wrong.owner = AccountId::new(2).unwrap();
    assert_eq!(codec.plan_skill179(initial, wrong, req), Err(T::WrongScope));
    let mut wrong = selection(initial);
    wrong.expected_role_revision = 0;
    assert_eq!(codec.plan_skill179(initial, wrong, req), Err(T::StaleRole));
    let mut wrong = req;
    wrong.scene = Skill179Scene::Other;
    assert!(
        codec
            .plan_skill179(initial, selection(initial), wrong)
            .is_err()
    );
    assert_eq!(
        codec.revalidate_skill179(initial, selection(initial), wrong, &pending),
        Err(T::RequestMismatch)
    );
    let bytes = pending.after_bytes();
    let identity = pending.after().identity();
    for (offset, error) in [
        (4, E::UnsupportedVersion),
        (6, E::RulesMismatch),
        (14, E::RevisionMismatch),
        (30, E::UnsupportedState),
        (31, E::UnsupportedState),
    ] {
        let mut damaged = bytes.to_vec();
        damaged[offset] ^= 1;
        recheck(&mut damaged);
        assert_eq!(codec.decode(&damaged, identity, 3), Err(error));
    }
    let mut damaged = bytes.to_vec();
    damaged[22..30].copy_from_slice(&u64::MAX.to_le_bytes());
    recheck(&mut damaged);
    assert_eq!(
        codec.decode(&damaged, identity, 3),
        Err(E::RevisionMismatch)
    );
    let mut damaged = bytes.to_vec();
    damaged[33..37].copy_from_slice(&u32::MAX.to_le_bytes());
    recheck(&mut damaged);
    assert_eq!(codec.decode(&damaged, identity, 3), Err(E::TooLarge));
    let mut damaged = bytes.to_vec();
    damaged[37] ^= 1;
    assert_eq!(
        codec.decode(&damaged, identity, 3),
        Err(E::ChecksumMismatch)
    );
    let mut damaged = bytes.to_vec();
    damaged[37] ^= 1;
    recheck(&mut damaged);
    assert!(matches!(
        codec.decode(&damaged, identity, 3),
        Err(E::Projection(_))
    ));
    let mut foreign = identity.clone();
    foreign.name = name(CJK);
    assert!(codec.decode(bytes, &foreign, 3).is_err());
    assert_eq!(
        codec.decode(&vec![0; MAX_NATIVE_PINNED_SKILL_BYTES + 1], identity, 3),
        Err(E::TooLarge)
    );
    let mut birth = prepared.live_bytes().to_vec();
    birth[14..22].copy_from_slice(&1u64.to_le_bytes());
    birth[22..30].copy_from_slice(&1u64.to_le_bytes());
    birth[30] = 1;
    birth[31..33].copy_from_slice(&10u16.to_le_bytes());
    recheck(&mut birth);
    assert_eq!(
        codec.decode(&birth, prepared.payload().identity(), 1),
        Err(E::UnsupportedState)
    );
}
