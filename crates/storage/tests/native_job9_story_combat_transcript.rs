use dof100_domain::native_early_story3145::{DUNGEON, MAZE, QUEST, route};
use dof100_domain::native_early_story3145_run::{
    CombatObservation, LoadObservation, MoveObservation,
};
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
use dof100_storage::native_job9_story_run_xp_candidate::{
    NativeJob9StoryDeathFacts, NativeJob9StoryObservedEvent as Obs, NativeJob9StoryRunXpCandidate,
};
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
fn candidate_with_bytes() -> (NativeJob9StoryRunXpCandidate, Vec<u8>) {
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
    let plan = codec
        .plan_first(accepted.after_bytes(), before, observed, &body)
        .unwrap();
    let paid = plan.after();
    let entry = NativeEntryRoleState::from_birth(before.birth().profile())
        .plan_first_story_entry(day, observed.run)
        .unwrap();
    assert!(
        NativeJob9StoryRunXpCandidate::new(
            paid,
            &NativeEntryRoleState::from_birth(before.birth().profile())
        )
        .is_err()
    );
    let bad = NativeEntryRoleState::from_birth(before.birth().profile())
        .plan_first_story_entry(day, NonZeroU64::new(21).unwrap())
        .unwrap();
    assert!(NativeJob9StoryRunXpCandidate::new(paid, &bad).is_err());
    (
        NativeJob9StoryRunXpCandidate::new(paid, &entry).unwrap(),
        plan.after_bytes().to_vec(),
    )
}

use dof100_domain::{
    native_dgn3_ground_roll::{
        NativeDgn3GroundFacts, NativeDgn3GroundRollCandidate, plan_native_dgn3_ground_roll,
    },
    native_dgn3_starter_wear::NativeDgn3WearDraw,
    native_early_story3145::{ActorObservation, CurrentRoomObservation},
    native_story::RoomPhase,
};
use dof100_storage::{
    native_job9_story_combat_transcript::{
        ObservedStoryWear, StoryTranscriptError, StoryTranscriptProjection,
    },
    native_pinned_job9_first_combat_codec::NativeJob9FirstCombatFacts,
};
const CLOSED: NativeJob9FirstCombatFacts = NativeJob9FirstCombatFacts {
    death: NativeJob9StoryDeathFacts {
        opal_active: Some(false),
        growth_contract_active: Some(false),
        settlement_started: Some(false),
        settlement_published: Some(false),
    },
    activity_side_effects_possible: Some(false),
    adventure_refresh_due: Some(false),
    festival_refresh_due: Some(false),
    pending_account_callback: Some(false),
    pet_or_other_quest_side_effects_possible: Some(false),
    repair_contract_active: Some(false),
    broken_equipment: Some(false),
    special_run_active: Some(false),
};
const MISS: NativeDgn3WearDraw = NativeDgn3WearDraw {
    weapon: 1,
    armor: 1,
    armor_part: None,
};
const HIT: NativeDgn3WearDraw = NativeDgn3WearDraw {
    weapon: 0,
    armor: 0,
    armor_part: Some(15),
};
fn start() -> StoryTranscriptProjection {
    let (run, _) = candidate_with_bytes();
    StoryTranscriptProjection::from_paid(run.paid_witness(), run.paid_entry_witness()).unwrap()
}
fn load_room(p: &StoryTranscriptProjection) -> StoryTranscriptProjection {
    p.plan_room(
        p.stamp(),
        Obs::Loaded(LoadObservation {
            visit: p.run().visit(),
            original_load_confirmed: true,
        }),
    )
    .unwrap()
}
fn source(p: &StoryTranscriptProjection, placement: u16, template: u32) -> CombatObservation {
    CombatObservation {
        visit: p.run().visit(),
        placement,
        template,
        original_death_confirmed: true,
    }
}
fn miss_roll(
    p: &StoryTranscriptProjection,
    e: CombatObservation,
    boss: bool,
) -> NativeDgn3GroundRollCandidate {
    let room = CurrentRoomObservation {
        entry: e.visit.entry,
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map: e.visit.map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    };
    let source = ActorObservation {
        entry: e.visit.entry,
        map: e.visit.map,
        placement: e.placement,
        template: e.template,
    };
    let facts = NativeDgn3GroundFacts {
        entry: Some(room.entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(p.run().projected_xp().level()),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    };
    // Chosen synthetic no-drop samples, not actual original RNG.
    let mut samples = vec![9999; 9];
    if boss {
        samples.push(999999);
    }
    plan_native_dgn3_ground_roll(room, source, facts, &samples).unwrap()
}
#[test]
fn exact_twenty_eight_source_actors_and_six_independent_wear_observations() {
    let mut p = start();
    let mut i = 0;
    let expected = [
        1456, 1664, 1872, 2080, 2266, 2452, 2638, 2824, 3010, 3196, 3382, 3568, 3754, 3940, 4126,
        4312, 4498, 4684, 4870, 5056, 5242, 5428, 5614, 5800, 5986, 6232, 6418, 6604,
    ];
    for (n, room) in route(QUEST, DUNGEON, MAZE).unwrap().iter().enumerate() {
        if n > 0 {
            p = p
                .plan_room(
                    p.stamp(),
                    Obs::Move(MoveObservation {
                        from: p.run().visit(),
                        to_map: room.map,
                        original_move_confirmed: true,
                    }),
                )
                .unwrap();
        }
        p = load_room(&p);
        assert_eq!(load_room(&p), p);
        let mut first = true;
        for actor in room.actors.iter().filter(|a| a.hostile) {
            let e = source(&p, actor.placement, actor.template);
            let roll = miss_roll(&p, e, actor.boss);
            let before = p.stamp();
            let d = p.plan_death(before, e, CLOSED, Some(&roll)).unwrap();
            assert_eq!(d.xp_projection().unwrap().after.total_exp(), expected[i]);
            assert!(d.appended_observations().is_empty());
            p = d.after().clone();
            assert_eq!(
                p.stamp().projected_role_revision,
                before.projected_role_revision + 1
            );
            assert_eq!(
                p.stamp().projected_asset_revision,
                before.projected_asset_revision
            );
            assert_eq!(
                p.plan_death(p.stamp(), e, CLOSED, None).unwrap().after(),
                &p
            );
            assert!(p.plan_death(p.stamp(), e, CLOSED, Some(&roll)).is_err());
            if first {
                assert!(p.awaiting_first_room_wear());
                let outcome = match n {
                    0 => ObservedStoryWear::KnownCommitted(HIT),
                    1 => ObservedStoryWear::KnownRolledBack(HIT),
                    _ => ObservedStoryWear::KnownNoChange(MISS),
                };
                let old = p.stamp();
                p = p.plan_wear(old, e, CLOSED, outcome).unwrap();
                assert_eq!(
                    p.stamp().projected_role_revision,
                    old.projected_role_revision + u64::from(n == 0)
                );
                assert_eq!(
                    p.stamp().projected_asset_revision,
                    old.projected_asset_revision + u64::from(n == 0)
                );
                assert!(!p.awaiting_first_room_wear());
                assert!(p.plan_wear(p.stamp(), e, CLOSED, outcome).is_err());
                first = false;
            }
            i += 1;
            assert_eq!(p.complete_observation(), i == 28);
        }
    }
    assert_eq!(i, 28);
    assert_eq!(p.records().len(), 45);
    assert_eq!(p.stamp().projected_role_revision, 55);
    assert_eq!(p.stamp().projected_asset_revision, 1);
    assert!(p.ground_observations().is_empty());
    p.verify_current(p.stamp(), p.run().projected_xp(), p.projected_starter())
        .unwrap();
}
#[test]
fn stale_scope_wrong_actor_unknown_effects_and_unresolved_wear_fail_closed() {
    let initial = start();
    let p = load_room(&initial);
    let e = source(&p, 402, 1);
    let roll = miss_roll(&p, e, false);
    assert_eq!(
        p.plan_death(initial.stamp(), e, CLOSED, Some(&roll)),
        Err(StoryTranscriptError::WrongScope)
    );
    assert_eq!(
        p.plan_death(
            p.stamp(),
            e,
            NativeJob9FirstCombatFacts {
                activity_side_effects_possible: None,
                ..CLOSED
            },
            Some(&roll)
        ),
        Err(StoryTranscriptError::UnknownEffects)
    );
    assert!(
        p.plan_death(p.stamp(), source(&p, 403, 1), CLOSED, Some(&roll))
            .is_err()
    );
    let q = p
        .plan_death(p.stamp(), e, CLOSED, Some(&roll))
        .unwrap()
        .after()
        .clone();
    let second = source(&q, 403, 1);
    let r = miss_roll(&q, second, false);
    assert_eq!(
        q.plan_death(q.stamp(), second, CLOSED, Some(&r)),
        Err(StoryTranscriptError::WearPending)
    );
    assert_eq!(
        q.plan_wear(
            q.stamp(),
            e,
            CLOSED,
            ObservedStoryWear::KnownCommitted(MISS)
        ),
        Err(StoryTranscriptError::InvalidWearOutcome)
    );
    assert_eq!(
        q.plan_wear(q.stamp(), e, CLOSED, ObservedStoryWear::KnownNoChange(HIT)),
        Err(StoryTranscriptError::InvalidWearOutcome)
    );
    assert!(!q.complete_observation());
    assert!(
        q.verify_current(
            q.stamp(),
            initial.run().projected_xp(),
            q.projected_starter()
        )
        .is_err()
    );
    assert_eq!(
        q.plan_room(
            q.stamp(),
            Obs::Move(MoveObservation {
                from: q.run().visit(),
                to_map: 76122,
                original_move_confirmed: true
            })
        ),
        Err(StoryTranscriptError::WearPending)
    );
}
