use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition,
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
    native_pinned_birth_codec::NativePinnedBirthCodec,
    native_pinned_live_codec::{
        NativePinnedLiveCodec, NativePinnedLiveCodecError, NativePinnedLiveSelection,
    },
    native_pinned_progression_codec::{
        MAX_NATIVE_PINNED_PROGRESSION_BYTES, NativePinnedProgressionCodec,
        NativePinnedProgressionCodecError as E, NativePinnedProgressionTransitionError as T,
        ValidatedNativePinnedProgressionPayload,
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
fn codec() -> NativePinnedProgressionCodec {
    NativePinnedProgressionCodec::new(NonZeroU64::MIN, PROFILE).unwrap()
}
fn selection(p: &ValidatedNativePinnedProgressionPayload) -> NativePinnedLiveSelection {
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
    p: &ValidatedNativePinnedProgressionPayload,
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

#[test]
fn actual_pinned_birth_tutorial_level2_and_move_equal_closed_canonical_proposals() {
    for (job, raw) in [(0, CJK), (9, NON_BMP), (10, CJK)] {
        let store = repository();
        let codec = codec();
        let old = NativePinnedLiveCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
        let birth_codec = NativePinnedBirthCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
        let req = request(&store, raw, job);
        let candidate = store.plan_pinned_birth(owner(), &req, 1766613600).unwrap();
        let prepared = codec.prepare_uncommitted_birth(&candidate).unwrap();
        let actual = store
            .commit_pinned_birth(
                owner(),
                &candidate,
                store
                    .observe_pinned_account(realm(), PROFILE, owner())
                    .unwrap()
                    .wallet(),
            )
            .unwrap();
        assert_eq!(codec.encode(actual.role()).unwrap(), prepared.live_bytes());
        assert_eq!(
            birth_codec.encode(actual.role()).unwrap(),
            prepared.birth_bytes()
        );
        assert!(old.encode(actual.role()).is_ok());
        let p = codec
            .decode(prepared.live_bytes(), actual.role().identity(), 0)
            .unwrap();
        assert_eq!(&p, prepared.payload());
        assert_eq!(p.live_progression(), OriginalLevelXp::level_one());
        assert!(p.live_skill179().is_none());
        assert_eq!(p.current_skills(), actual.role().current_skills());
        assert_eq!(p.raw_accepted_quests(), &[]);
        assert_eq!(p.raw_completed_quests(), &[]);
        assert_eq!(p.birth_bytes(), prepared.birth_bytes());

        // Independent pure trusted synthetic settled run; not proof of the Memory repository receipt.
        let (origin, run, proof) = pure_run(&p, 17);
        let proposed = codec
            .plan_tutorial_completion(&p, selection(&p), origin, &run, proof)
            .unwrap();
        codec
            .revalidate_tutorial_completion(&p, selection(&p), origin, &run, proof, &proposed)
            .unwrap();
        let session = settle(&store, actual.role().identity().id, job);
        let actual_tutor = store
            .commit_pinned_tutorial(realm(), PROFILE, owner(), &session)
            .unwrap();
        assert_eq!(
            codec.encode(actual_tutor.role()).unwrap(),
            proposed.after_bytes()
        );
        assert!(old.encode(actual_tutor.role()).is_ok());

        let current = proposed.after();
        let level = codec
            .plan_fixed_level2(current, selection(current), &proposed, origin, &run, proof)
            .unwrap();
        codec
            .revalidate_fixed_level2(
                current,
                selection(current),
                &proposed,
                origin,
                &run,
                proof,
                &level,
            )
            .unwrap();
        assert_eq!(level.progression().applied_character_exp, 1000);
        assert_eq!(level.progression().natural_points_increase.sp, 30);
        let actual_level = store
            .commit_pinned_tutorial_level2(realm(), PROFILE, owner(), &session, &actual_tutor)
            .unwrap();
        assert_eq!(
            codec.encode(actual_level.role()).unwrap(),
            level.after_bytes()
        );
        assert_eq!(
            old.encode(actual_level.role()),
            Err(NativePinnedLiveCodecError::RevisionMismatch)
        );
        let lvl2 = codec
            .decode(level.after_bytes(), actual_level.role().identity(), 2)
            .unwrap();
        assert_eq!(&lvl2, level.after());
        assert_eq!(
            lvl2.live_progression(),
            OriginalLevelXp::restore(2, 1000).unwrap()
        );
        assert_eq!(lvl2.live_skill179(), actual_level.role().live_skill179());
        assert_eq!(lvl2.live_skill179().unwrap().scope().revision, 0);
        assert_eq!(lvl2.live_skill179().unwrap().available_sp(), 30);
        assert_eq!(lvl2.current_skill_paid_sp(), 0);
        assert_eq!(lvl2.current_skills(), actual.role().current_skills());
        assert_eq!(lvl2.birth_bytes(), prepared.birth_bytes());
        assert_eq!(lvl2.identity().name.raw(), raw);
        assert_eq!(
            old.decode(level.after_bytes(), lvl2.identity(), 2),
            Err(NativePinnedLiveCodecError::InvalidMagic)
        );

        let selected = store
            .select_pinned_starter_role(realm(), PROFILE, owner(), lvl2.identity().id, 2)
            .unwrap();
        let live = selected.role().live_starter();
        let item = live.instances()[0];
        let r = StarterMoveRequest {
            scope: live.scope(),
            local_id: item.local_id,
            item: item.item,
            source: item.position,
            target: StarterMoveTarget::AutoBag,
        };
        let plan = codec.plan_starter_move(&lvl2, selection(&lvl2), r).unwrap();
        codec
            .revalidate_starter_move(&lvl2, selection(&lvl2), r, &plan)
            .unwrap();
        let moved = store
            .commit_pinned_starter_move(realm(), PROFILE, owner(), &selected, r)
            .unwrap();
        assert_eq!(codec.encode(moved.role()).unwrap(), plan.after_bytes());
        assert_eq!(
            old.encode(moved.role()),
            Err(NativePinnedLiveCodecError::RevisionMismatch)
        );
        let after = codec
            .decode(plan.after_bytes(), moved.role().identity(), 3)
            .unwrap();
        assert_eq!(
            after.live_starter().instances()[0].position,
            BirthEquipmentPosition::Bag(9)
        );
        assert_eq!(after.live_progression(), lvl2.live_progression());
        assert_eq!(after.live_skill179(), lvl2.live_skill179());
        assert_eq!(after.birth_bytes(), prepared.birth_bytes());
        assert_eq!(after.live_starter().scope().revision, 1);
        assert_eq!(
            codec.revalidate_fixed_level2(
                &after,
                selection(&after),
                &proposed,
                origin,
                &run,
                proof,
                &level
            ),
            Err(T::RequestMismatch)
        );
    }
}

#[test]
fn fixed_level2_requires_exact_prior_tutorial_current_proof_and_full_revision() {
    let store = repository();
    let codec = codec();
    let c = store
        .plan_pinned_birth(owner(), &request(&store, CJK, 0), 1766613600)
        .unwrap();
    let prepared = codec.prepare_uncommitted_birth(&c).unwrap();
    let p = prepared.payload();
    let (origin, run, proof) = pure_run(p, 17);
    let tutor = codec
        .plan_tutorial_completion(p, selection(p), origin, &run, proof)
        .unwrap();
    let current = tutor.after();
    let (wrong_origin, wrong_run, wrong_proof) = pure_run(p, 18);
    assert_eq!(
        codec.plan_fixed_level2(
            current,
            selection(current),
            &tutor,
            wrong_origin,
            &wrong_run,
            wrong_proof
        ),
        Err(T::RequestMismatch)
    );
    assert_eq!(
        codec.plan_fixed_level2(p, selection(p), &tutor, origin, &run, proof),
        Err(T::StaleRole)
    );
    let mut wrong = selection(current);
    wrong.expected_role_revision = 0;
    assert_eq!(
        codec.plan_fixed_level2(current, wrong, &tutor, origin, &run, proof),
        Err(T::StaleRole)
    );
    let mut wrong = selection(current);
    wrong.owner = AccountId::new(2).unwrap();
    assert_eq!(
        codec.plan_fixed_level2(current, wrong, &tutor, origin, &run, proof),
        Err(T::WrongScope)
    );
    let level = codec
        .plan_fixed_level2(current, selection(current), &tutor, origin, &run, proof)
        .unwrap();
    assert_eq!(
        codec.plan_fixed_level2(
            level.after(),
            selection(level.after()),
            &tutor,
            origin,
            &run,
            proof
        ),
        Err(T::StaleRole)
    );
    assert_eq!(
        codec.plan_tutorial_completion(current, selection(current), origin, &run, proof),
        Err(T::AlreadyFinished)
    );
    assert_eq!(
        codec.revalidate_fixed_level2(
            current,
            selection(current),
            &tutor,
            wrong_origin,
            &wrong_run,
            wrong_proof,
            &level
        ),
        Err(T::RequestMismatch)
    );
    let live = current.live_starter();
    let row = live.instances()[0];
    let move_request = StarterMoveRequest {
        scope: live.scope(),
        local_id: row.local_id,
        item: row.item,
        source: row.position,
        target: StarterMoveTarget::AutoBag,
    };
    let moved = codec
        .plan_starter_move(current, selection(current), move_request)
        .unwrap();
    assert_eq!(
        codec.plan_fixed_level2(
            moved.after(),
            selection(moved.after()),
            &tutor,
            origin,
            &run,
            proof
        ),
        Err(T::StaleRole)
    );
    assert!(
        codec
            .revalidate_fixed_level2(
                current,
                selection(current),
                &tutor,
                origin,
                &run,
                proof,
                &level
            )
            .is_ok()
    );
    // Pure proposals did not create anything.
    assert!(
        store
            .observe_pinned_account(realm(), PROFILE, owner())
            .unwrap()
            .roster()
            .is_empty()
    );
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
fn canonical_decoder_rejects_recomputed_invalid_header_skill_revision_and_projection() {
    let store = repository();
    let codec = codec();
    let c = store
        .plan_pinned_birth(owner(), &request(&store, CJK, 0), 1766613600)
        .unwrap();
    let prepared = codec.prepare_uncommitted_birth(&c).unwrap();
    let p = prepared.payload();
    let (origin, run, proof) = pure_run(p, 17);
    let tutor = codec
        .plan_tutorial_completion(p, selection(p), origin, &run, proof)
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
    let bytes = level.after_bytes();
    let identity = level.after().identity();
    assert_eq!(codec.decode(bytes, identity, 1), Err(E::RevisionMismatch));
    let mut corrupt = bytes.to_vec();
    corrupt[7] ^= 1;
    assert_eq!(
        codec.decode(&corrupt, identity, 2),
        Err(E::ChecksumMismatch)
    );
    let mut corrupt = bytes.to_vec();
    corrupt[4] = 3;
    recheck(&mut corrupt);
    assert_eq!(
        codec.decode(&corrupt, identity, 2),
        Err(E::UnsupportedVersion)
    );
    let mut corrupt = bytes.to_vec();
    corrupt[6] ^= 1;
    recheck(&mut corrupt);
    assert_eq!(codec.decode(&corrupt, identity, 2), Err(E::RulesMismatch));
    for offset in [22, 23, 31, 32, 40, 42] {
        let mut corrupt = bytes.to_vec();
        corrupt[offset] ^= 1;
        recheck(&mut corrupt);
        assert_eq!(
            codec.decode(&corrupt, identity, 2),
            Err(E::UnsupportedState)
        );
    }
    // Rewrite full outer revision and checksum, but the inner exact projected revision cannot follow.
    let mut corrupt = bytes.to_vec();
    corrupt[14..22].copy_from_slice(&3u64.to_le_bytes());
    recheck(&mut corrupt);
    assert_eq!(
        codec.decode(&corrupt, identity, 3),
        Err(E::Projection(NativePinnedLiveCodecError::RevisionMismatch))
    );
    let mut corrupt = bytes.to_vec();
    corrupt[48] ^= 1;
    recheck(&mut corrupt);
    assert_eq!(
        codec.decode(&corrupt, identity, 2),
        Err(E::Projection(NativePinnedLiveCodecError::ChecksumMismatch))
    );
    let mut corrupt = bytes.to_vec();
    corrupt[44..48].copy_from_slice(&u32::MAX.to_le_bytes());
    recheck(&mut corrupt);
    assert_eq!(codec.decode(&corrupt, identity, 2), Err(E::TooLarge));
    let mut corrupt = bytes.to_vec();
    let end = corrupt.len() - 4;
    corrupt.insert(end, 0);
    recheck(&mut corrupt);
    assert_eq!(codec.decode(&corrupt, identity, 2), Err(E::TrailingData));
    let mut foreign = identity.clone();
    foreign.name = name(NON_BMP);
    assert!(codec.decode(bytes, &foreign, 2).is_err());
    assert_eq!(
        codec.decode(
            &vec![0; MAX_NATIVE_PINNED_PROGRESSION_BYTES + 1],
            identity,
            2
        ),
        Err(E::TooLarge)
    );
    // A forged Lv2 envelope over not-yet-completed tutorial projection is still invalid.
    let mut before = prepared.live_bytes().to_vec();
    before[14..22].copy_from_slice(&1u64.to_le_bytes());
    before[22] = 2;
    before[23..31].copy_from_slice(&1000u64.to_le_bytes());
    before[31] = 1;
    before[42..44].copy_from_slice(&30u16.to_le_bytes());
    recheck(&mut before);
    assert_eq!(
        codec.decode(&before, p.identity(), 1),
        Err(E::UnsupportedState)
    );
}

#[test]
fn actual_skill_training_and_refund_to_initial_rank_remain_unsupported() {
    let store = repository();
    let codec = codec();
    let req = request(&store, NON_BMP, 9);
    let c = store.plan_pinned_birth(owner(), &req, 1766613600).unwrap();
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
    let mut s = settle(&store, id, 9);
    let proof = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(), &s)
        .unwrap();
    let actual = store
        .commit_pinned_tutorial_level2(realm(), PROFILE, owner(), &s, &proof)
        .unwrap();
    assert!(codec.encode(actual.role()).is_ok());
    s.plan_memory_return(&proof).unwrap();
    for (rev, direction) in [
        (2, Skill179Direction::Learn),
        (3, Skill179Direction::Refund),
    ] {
        let town = SyntheticPinnedPostTutorialTownObservation {
            realm: realm(),
            profile_id: PROFILE,
            owner: owner(),
            character: id,
            role_revision: rev,
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
            direction: 5,
        };
        let selected = store
            .select_pinned_skill179_role(owner(), &s, &proof, town)
            .unwrap();
        let state = selected.role().live_skill179().unwrap();
        let row = state.skills().iter().find(|r| r.id == 179);
        let r = Skill179Request {
            scope: state.scope(),
            scene: Skill179Scene::Town,
            skill: 179,
            direction,
            count: 1,
            expected_rank: row.map_or(0, |r| r.rank),
            expected_slot: row.map(|r| r.slot),
        };
        let result = store
            .commit_pinned_skill179(owner(), &selected, town, r)
            .unwrap();
        assert!(codec.encode(result.role()).is_err());
    }
    let row = store
        .load_pinned_role(realm(), PROFILE, owner(), id)
        .unwrap();
    assert_eq!(row.current_skills(), actual.role().current_skills());
    assert_eq!(row.current_skill_paid_sp(), 0);
    assert_eq!(row.live_skill179().unwrap().scope().revision, 2);
    assert!(codec.encode(&row).is_err());
}
