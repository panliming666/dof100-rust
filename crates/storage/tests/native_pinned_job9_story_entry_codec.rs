use dof100_domain::native_entry_state::NativeEntryRoleState;
use dof100_domain::{
    AccountId, NativeRealmKey,
    content_stage::{ContentAdmission, ContentStage, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::native_pinned_job9_story_entry_codec::{
    NativePinnedJob9StoryEntryCodec, TrustedNativeJob9StoryEntrance,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_job9_story_entry_stage::NativeStoryEntryStageError,
    native_pinned_job9_quest_codec::NativePinnedJob9QuestCodec,
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::num::NonZeroU64;
const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
fn selection(p: &ValidatedNativePinnedJob9TutorialPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
    }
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
fn exact_closed_paid_entry_and_single_fatigue_proposal() {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    let store = MemoryNativeBirthRepository::new_pinned_synthetic(
        SyntheticBirthRealm {
            realm,
            world_revision: 8,
            next_id: 100,
            configured_max: 50,
            accounts: vec![SyntheticBirthAccount {
                owner,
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
    let account = store.observe_pinned_account(realm, PROFILE, owner).unwrap();
    let request = NativePinnedRosterRequest {
        realm,
        profile_id: PROFILE.into(),
        owner,
        expected_world_revision: account.world_revision(),
        expected_account_revision: account.roster_revision(),
        name: NativeEncodedRoleName::new(
            VerifiedNativeNameProfile::require(PROFILE).unwrap(),
            b"Quest9",
        )
        .unwrap(),
        job: 9,
        raw_branch: 1,
    };
    let proposal = store
        .plan_pinned_birth(owner, &request, 1766613600)
        .unwrap();
    let role = store
        .commit_pinned_birth(owner, &proposal, account.wallet())
        .unwrap()
        .role()
        .clone();
    let tutor = NativePinnedJob9TutorialCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let quest = NativePinnedJob9QuestCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let original = tutor.encode_fresh(&role).unwrap();
    let p = tutor.decode(&original, role.identity(), 0).unwrap();
    assert!(
        quest
            .plan_first(&original, &p, selection(&p), 3145)
            .is_err()
    );
    let scope = NativeJob9TutorialScope {
        realm,
        owner,
        character: role.identity().id,
        run: NonZeroU64::MIN,
    };
    let start = tutor
        .plan_event(&p, selection(&p), Event::Start(scope))
        .unwrap();
    let mut p = start.after().clone();
    let mut bytes = start.after_bytes().to_vec();
    for room in ordinary_tutorial(9).unwrap().rooms {
        let next = tutor
            .plan_event(
                &p,
                selection(&p),
                Event::Loaded(TrustedJob9TutorialLoad {
                    scope,
                    expected_revision: p.ledger().unwrap().revision(),
                    map: room.map,
                    x: room.x,
                    y: room.y,
                }),
            )
            .unwrap();
        p = next.after().clone();
        bytes = next.after_bytes().to_vec();
        for &actor in room.enemies {
            let next = tutor
                .plan_event(
                    &p,
                    selection(&p),
                    Event::Death(TrustedJob9TutorialDeath {
                        scope,
                        expected_revision: p.ledger().unwrap().revision(),
                        map: room.map,
                        actor,
                    }),
                )
                .unwrap();
            p = next.after().clone();
            bytes = next.after_bytes().to_vec();
        }
    }
    let accepted = quest.plan_first(&bytes, &p, selection(&p), 3145).unwrap();
    let before = accepted.after();
    let codec = NativePinnedJob9StoryEntryCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let day = before.birth().profile().fatigue_day();
    let observed = TrustedNativeJob9StoryEntrance {
        selection: NativePinnedLiveSelection {
            expected_role_revision: 25,
            ..selection(&p)
        },
        day,
        run: NonZeroU64::new(20).unwrap(),
        town: 38,
        area: 2,
        party_size: 1,
    };
    let mut body = [0; 25];
    body[..4].copy_from_slice(&3u32.to_le_bytes());
    for bad in [
        TrustedNativeJob9StoryEntrance {
            area: 0,
            ..observed
        },
        TrustedNativeJob9StoryEntrance {
            party_size: 2,
            ..observed
        },
        TrustedNativeJob9StoryEntrance {
            day: dof100_domain::FatigueDay::from_ordinal(day.ordinal() + 1),
            ..observed
        },
        TrustedNativeJob9StoryEntrance {
            selection: selection(&p),
            ..observed
        },
    ] {
        assert!(
            codec
                .plan_first(accepted.after_bytes(), before, bad, &body)
                .is_err()
        );
    }
    let mut old_padded = [0; 25];
    old_padded[..5].copy_from_slice(&[16, 0, 3, 0, 0]);
    let mut wrong_dungeon = body;
    wrong_dungeon[2] = 1;
    let mut wrong_difficulty = body;
    wrong_difficulty[4] = 1;
    let mut unknown_tail = body;
    unknown_tail[24] = 1;
    let extra_tail = [body.as_slice(), &[0]].concat();
    for wrong in [
        &[16, 0, 3, 0, 0][..],
        &old_padded,
        &body[..5],
        &body[..24],
        &wrong_dungeon,
        &wrong_difficulty,
        &unknown_tail,
        &extra_tail,
    ] {
        assert_eq!(
            codec
                .plan_first(accepted.after_bytes(), before, observed, wrong)
                .err(),
            Some(
                dof100_storage::native_pinned_job9_story_entry_codec::NativePinnedJob9StoryEntryError::WrongRequest
            )
        );
    }
    let plan = codec
        .plan_first(accepted.after_bytes(), before, observed, &body)
        .unwrap();
    // No inferred release stages. This trusted, synthetic operator rule
    // merely verifies policy behavior over the actual original DGN3 route.
    let empty = StageManifest::default();
    let configured = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::Story {
            quest: 3145,
            dungeon: 3,
            maze: 1,
        },
        required_stage: ContentStage::Level90,
    }])
    .unwrap();
    let prior_bytes = accepted.after_bytes().to_vec();
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
        ContentStage::Level100,
    ] {
        let policy = ProgressionPolicy::new(stage);
        let unannotated = codec.plan_first_with_stage(
            accepted.after_bytes(),
            before,
            observed,
            &body,
            policy,
            &empty,
        );
        let annotated = codec.plan_first_with_stage(
            accepted.after_bytes(),
            before,
            observed,
            &body,
            policy,
            &configured,
        );
        if stage == ContentStage::Level100 {
            assert_eq!(unannotated.unwrap(), plan);
        } else {
            assert_eq!(
                unannotated,
                Err(NativeStoryEntryStageError::StageDenied(
                    ContentAdmission::UnknownRequirement
                ))
            );
        }
        if stage == ContentStage::Level86 {
            assert_eq!(
                annotated,
                Err(NativeStoryEntryStageError::StageDenied(
                    ContentAdmission::StageLocked
                ))
            );
        } else {
            assert_eq!(annotated.unwrap(), plan);
        }
        for (bad_observed, bad_body) in [
            (observed, &old_padded[..]),
            (
                TrustedNativeJob9StoryEntrance {
                    selection: selection(&p),
                    ..observed
                },
                &body[..],
            ),
        ] {
            let original = codec
                .plan_first(accepted.after_bytes(), before, bad_observed, bad_body)
                .unwrap_err();
            assert_eq!(
                codec.plan_first_with_stage(
                    accepted.after_bytes(),
                    before,
                    bad_observed,
                    bad_body,
                    policy,
                    &empty,
                ),
                Err(NativeStoryEntryStageError::Original(original))
            );
        }
    }
    assert_eq!(accepted.after_bytes(), prior_bytes);
    assert_eq!(before.revision(), 25);
    let now = plan.after();
    assert_eq!(now.revision(), 26);
    assert_eq!(now.quest(), before);
    assert_eq!(
        (
            now.dungeon(),
            now.difficulty(),
            now.maze(),
            now.first_map(),
            now.first_cell()
        ),
        (3, 0, 1, 76121, (0, 1))
    );
    assert_eq!(
        codec
            .decode(plan.after_bytes(), now.identity(), 26)
            .unwrap(),
        *now
    );
    assert!(
        codec
            .decode(plan.after_bytes(), now.identity(), 25)
            .is_err()
    );
    assert!(
        quest
            .decode(plan.after_bytes(), now.identity(), 26)
            .is_err()
    );
    for i in [0, 6, 14, 22, 38, 42, plan.after_bytes().len() - 5] {
        let mut bad = plan.after_bytes().to_vec();
        bad[i] ^= 0x80;
        repair_crc(&mut bad);
        assert!(
            codec.decode(&bad, now.identity(), 26).is_err(),
            "changed {i}"
        );
    }
    let birth = before.birth().profile();
    let initial = NativeEntryRoleState::from_birth(birth);
    let paid = initial.plan_first_story_entry(day, observed.run).unwrap();
    assert_eq!(initial.fatigue().remaining(), 156);
    assert_eq!(paid.fatigue().remaining(), 155);
    assert_eq!(
        paid.fatigue().consumed_entries().collect::<Vec<_>>(),
        [observed.run]
    );
    assert!(paid.plan_first_story_entry(day, observed.run).is_err());
    assert_eq!(
        NativeEntryRoleState::validate_first_story_entry(birth, day, 156, 155, observed.run)
            .unwrap(),
        paid
    );
    assert!(
        NativeEntryRoleState::validate_first_story_entry(birth, day, 156, 154, observed.run)
            .is_err()
    );
    assert!(
        paid.plan_daily_refresh(dof100_domain::FatigueDay::from_ordinal(day.ordinal() + 1))
            .is_err()
    );
    assert_eq!(
        store
            .load_pinned_role(realm, PROFILE, owner, role.identity().id)
            .unwrap(),
        role
    );
}
