use dof100_domain::content_stage::ContentStage;
use dof100_domain::native_early_story3145_run::{LoadObservation, MoveObservation};
use dof100_domain::native_entry_state::NativeEntryRoleState;
use dof100_domain::{
    AccountId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_tutorial::ordinary_tutorial,
};
use dof100_server::native_job9_story_room_session_plan::{
    NativeJob9StoryRoomCurrent, NativeJob9StoryRoomEffects, NativeJob9StoryRoomEpoch,
    NativeJob9StoryRoomPlanError as E, NativeJob9StoryRoomSessionPlan,
};
use dof100_storage::native_pinned_job9_story_entry_codec::ValidatedNativePinnedJob9StoryEntryPayload;
use dof100_storage::native_pinned_job9_story_entry_codec::{
    NativePinnedJob9StoryEntryCodec, TrustedNativeJob9StoryEntrance,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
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
fn fixture() -> (
    ValidatedNativePinnedJob9StoryEntryPayload,
    NativeEntryRoleState,
) {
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
    let request = dof100_wire::NativeStoryEntry16Request::decode(&body).unwrap();
    assert_eq!(request.requested_dungeon(), 3);
    assert_eq!(request.requested_difficulty(), 0);
    assert_eq!(request.opaque_tail(), &[0; 20]);
    let plan = codec
        .plan_first(accepted.after_bytes(), before, observed, request.raw())
        .unwrap();
    let paid = plan.after();
    let entry = NativeEntryRoleState::from_birth(before.birth().profile())
        .plan_first_story_entry(day, observed.run)
        .unwrap();
    (paid.clone(), entry)
}
const CLOSED: NativeJob9StoryRoomEffects = NativeJob9StoryRoomEffects {
    selected_current_owner: Some(true),
    ordinary_story: Some(true),
    player_dead: Some(false),
    settlement_started: Some(false),
    settlement_published: Some(false),
    broken_equipment: Some(false),
    auto_repair_contract_active: Some(false),
    elite_deployment_active: Some(false),
    team_buff_active: Some(false),
    privilege_buff_active: Some(false),
    special_room_active: Some(false),
    pending_story_object: Some(false),
    activity_side_effects_possible: Some(false),
    adventure_refresh_due: Some(false),
    festival_refresh_due: Some(false),
    pending_account_callback: Some(false),
};
fn epoch(p: &ValidatedNativePinnedJob9StoryEntryPayload) -> NativeJob9StoryRoomEpoch {
    let id = p.identity();
    NativeJob9StoryRoomEpoch {
        realm: id.realm,
        owner: id.owner,
        character: id.id,
        stage: ContentStage::Level100,
        stage_revision: 0,
        world_revision: 99,
        role_revision: p.revision(),
        role_entry_revision: p.entry_revision(),
        roster_revision: 8,
        wallet_revision: 7,
        account_entry_revision: 0,
        material_revision: Some(2),
        shared_document_revision: NonZeroU64::MIN,
        day: p.day(),
    }
}
fn current<'a>(
    p: &'a ValidatedNativePinnedJob9StoryEntryPayload,
    e: &'a NativeEntryRoleState,
    plan: &NativeJob9StoryRoomSessionPlan,
) -> NativeJob9StoryRoomCurrent<'a> {
    NativeJob9StoryRoomCurrent {
        paid: p,
        entry: e,
        epoch: plan.epoch(),
        effects: CLOSED,
        observation_revision: plan.observation_revision(),
    }
}
fn load(plan: &NativeJob9StoryRoomSessionPlan) -> LoadObservation {
    LoadObservation {
        visit: plan.visit(),
        original_load_confirmed: true,
    }
}
fn movement(plan: &NativeJob9StoryRoomSessionPlan, map: u32) -> MoveObservation {
    MoveObservation {
        from: plan.visit(),
        to_map: map,
        original_move_confirmed: true,
    }
}
fn move_body(x: u8, y: u8) -> [u8; 64] {
    let mut b = [0; 64];
    b[0] = x;
    b[1] = y;
    b
}
#[test]
fn exact_current_paid_observation_load_move_and_revisit_never_change_persistent_epoch() {
    let (paid, entry) = fixture();
    let initial_epoch = epoch(&paid);
    let initial =
        NativeJob9StoryRoomSessionPlan::prepare(&paid, &entry, initial_epoch, CLOSED).unwrap();
    assert!(!initial.loaded());
    assert_eq!(initial.visit().map, 76121);
    assert_eq!(initial.observation_revision(), 0);
    assert!(
        initial
            .plan_move(
                current(&paid, &entry, &initial),
                &move_body(1, 1),
                movement(&initial, 76122)
            )
            .is_err()
    );
    let p = initial
        .plan_loaded(current(&paid, &entry, &initial), load(&initial))
        .unwrap();
    assert_eq!(p.before(), &initial);
    assert!(p.changes_observation());
    let loaded = p.after();
    assert!(loaded.loaded());
    assert_eq!(loaded.observation_revision(), 1);
    assert_eq!(loaded.epoch(), initial_epoch);
    let replay = loaded
        .plan_loaded(current(&paid, &entry, loaded), load(loaded))
        .unwrap();
    assert!(!replay.changes_observation());
    let next = loaded
        .plan_move(
            current(&paid, &entry, loaded),
            &move_body(1, 1),
            movement(loaded, 76122),
        )
        .unwrap();
    assert_eq!(next.after().visit().map, 76122);
    assert!(!next.after().loaded());
    assert_eq!(next.after().observation_revision(), 2);
    let ready = next
        .after()
        .plan_loaded(current(&paid, &entry, next.after()), load(next.after()))
        .unwrap();
    let back = ready
        .after()
        .plan_move(
            current(&paid, &entry, ready.after()),
            &move_body(0, 1),
            movement(ready.after(), 76121),
        )
        .unwrap();
    assert_eq!(back.after().visit().map, 76121);
    assert_eq!(back.after().epoch(), initial_epoch);
    assert_eq!(back.after().observation_revision(), 4);
    assert!(
        back.after()
            .plan_loaded(current(&paid, &entry, back.after()), load(&initial))
            .is_err()
    );
    assert_eq!(paid.revision(), 26);
    assert_eq!(entry.fatigue().remaining(), 155);
    assert_eq!(paid.quest().live_progression().total_exp(), 1248);
}
#[test]
fn unknown_material_or_source_side_effects_and_stale_revisions_refuse_plan() {
    let (paid, entry) = fixture();
    let ep = epoch(&paid);
    assert_eq!(
        NativeJob9StoryRoomSessionPlan::prepare(
            &paid,
            &entry,
            NativeJob9StoryRoomEpoch {
                material_revision: None,
                ..ep
            },
            CLOSED
        )
        .err(),
        Some(E::InvalidEpoch)
    );
    for effects in [
        NativeJob9StoryRoomEffects {
            auto_repair_contract_active: None,
            ..CLOSED
        },
        NativeJob9StoryRoomEffects {
            broken_equipment: Some(true),
            ..CLOSED
        },
        NativeJob9StoryRoomEffects {
            activity_side_effects_possible: None,
            ..CLOSED
        },
        NativeJob9StoryRoomEffects {
            adventure_refresh_due: Some(true),
            ..CLOSED
        },
        NativeJob9StoryRoomEffects {
            selected_current_owner: None,
            ..CLOSED
        },
        NativeJob9StoryRoomEffects {
            settlement_started: Some(true),
            ..CLOSED
        },
    ] {
        assert_eq!(
            NativeJob9StoryRoomSessionPlan::prepare(&paid, &entry, ep, effects).err(),
            Some(E::UnsupportedOrUnknownSideEffects)
        );
    }
    let start = NativeJob9StoryRoomSessionPlan::prepare(&paid, &entry, ep, CLOSED).unwrap();
    for changed in [
        NativeJob9StoryRoomEpoch {
            world_revision: 100,
            ..ep
        },
        NativeJob9StoryRoomEpoch {
            material_revision: Some(3),
            ..ep
        },
        NativeJob9StoryRoomEpoch {
            wallet_revision: 8,
            ..ep
        },
        NativeJob9StoryRoomEpoch {
            shared_document_revision: NonZeroU64::new(2).unwrap(),
            ..ep
        },
        NativeJob9StoryRoomEpoch {
            stage_revision: 1,
            ..ep
        },
        NativeJob9StoryRoomEpoch {
            day: dof100_domain::FatigueDay::from_ordinal(ep.day.ordinal() + 1),
            ..ep
        },
    ] {
        assert_eq!(
            start
                .plan_loaded(
                    NativeJob9StoryRoomCurrent {
                        epoch: changed,
                        ..current(&paid, &entry, &start)
                    },
                    load(&start)
                )
                .err(),
            Some(E::StaleEpoch)
        );
    }
    let p = start
        .plan_loaded(current(&paid, &entry, &start), load(&start))
        .unwrap();
    let cur = p.after();
    assert_eq!(
        cur.plan_loaded(current(&paid, &entry, &start), load(cur))
            .err(),
        Some(E::StaleVisit)
    );
    let invalid = NativeJob9StoryRoomEffects {
        festival_refresh_due: None,
        ..CLOSED
    };
    assert_eq!(
        cur.plan_loaded(
            NativeJob9StoryRoomCurrent {
                effects: invalid,
                ..current(&paid, &entry, cur)
            },
            load(cur)
        )
        .err(),
        Some(E::UnsupportedOrUnknownSideEffects)
    );
    assert!(
        cur.plan_move(
            current(&paid, &entry, cur),
            &move_body(2, 1),
            movement(cur, 76123)
        )
        .is_err()
    );
    assert!(
        cur.plan_move(
            current(&paid, &entry, cur),
            &move_body(1, 1),
            movement(cur, 76123)
        )
        .is_err()
    );
    let mut layer = move_body(1, 1);
    layer[10] = 1;
    assert_eq!(
        cur.plan_move(current(&paid, &entry, cur), &layer, movement(cur, 76122))
            .err(),
        Some(E::InvalidMove)
    );
    assert_eq!(
        cur.plan_move(current(&paid, &entry, cur), &[0; 100], movement(cur, 76122))
            .err(),
        Some(E::InvalidMove)
    );
}
