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
    NativeJob9StoryDeathFacts, NativeJob9StoryRunXpCandidate,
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
    native_dgn3_ground_roll::NativeDgn3GroundFacts,
    native_dgn3_starter_wear::NativeDgn3WearDraw,
    native_early_story3145_terminal::{RoleVersion, TerminalObservation},
};
use dof100_storage::{
    native_job9_story_combat_transcript::ObservedStoryWear,
    native_pinned_job9_first_combat_codec::NativeJob9FirstCombatFacts,
    native_pinned_job9_story_combat_codec::{
        NativePinnedJob9StoryCombatCodec, ObservedCombatHistory,
    },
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
fn ground(entry: dof100_domain::native_story::StoryEntry, level: u8) -> NativeDgn3GroundFacts {
    NativeDgn3GroundFacts {
        entry: Some(entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(level),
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
    }
}
fn crc(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 0 {
                c >> 1
            } else {
                (c >> 1) ^ 0xedb88320
            };
        }
    }
    !c
}
fn recalc(b: &mut [u8]) {
    let n = b.len() - 4;
    let sum = crc(&b[..n]);
    b[n..].copy_from_slice(&sum.to_le_bytes());
}
#[test]
fn full_history_canonical_current_asset_roundtrips_and_separate_ready() {
    let (admitted, paid_bytes) = candidate_with_bytes();
    let paid = admitted.paid_witness();
    let entry = admitted.paid_entry_witness();
    let codec = NativePinnedJob9StoryCombatCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let mut history = Vec::new();
    let mut p = codec
        .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
        .unwrap();
    let mut visit = admitted.visit();
    let expected = [
        1456, 1664, 1872, 2080, 2266, 2452, 2638, 2824, 3010, 3196, 3382, 3568, 3754, 3940, 4126,
        4312, 4498, 4684, 4870, 5056, 5242, 5428, 5614, 5800, 5986, 6232, 6418, 6604,
    ];
    let mut i = 0;
    for (room_index, room) in route(QUEST, DUNGEON, MAZE).unwrap().iter().enumerate() {
        if room_index != 0 {
            history.push(ObservedCombatHistory::Move(MoveObservation {
                from: visit,
                to_map: room.map,
                original_move_confirmed: true,
            }));
            visit.map = room.map;
            visit.ordinal += 1;
        }
        history.push(ObservedCombatHistory::Load(LoadObservation {
            visit,
            original_load_confirmed: true,
        }));
        for (index, actor) in room.actors.iter().filter(|a| a.hostile).enumerate() {
            let observation = CombatObservation {
                visit,
                placement: actor.placement,
                template: actor.template,
                original_death_confirmed: true,
            };
            let mut samples = vec![9999; 9];
            if actor.boss {
                samples.push(999999);
            }
            history.push(ObservedCombatHistory::Death {
                observation,
                facts: CLOSED,
                ground: ground(visit.entry, p.payload().live_progression().level()),
                samples,
            });
            p = codec
                .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
                .unwrap();
            let role = p.payload();
            assert_eq!(role.live_progression().total_exp(), expected[i]);
            assert_eq!(role.live_assets().gear().len(), 6);
            assert_eq!(
                codec
                    .decode(p.bytes(), paid.identity(), role.revision(), entry)
                    .unwrap(),
                *role
            );
            assert!(!role.quest_ready());
            if index == 0 {
                let draw = NativeDgn3WearDraw {
                    weapon: 0,
                    armor: 0,
                    armor_part: Some(15),
                };
                let outcome = if room_index == 0 {
                    ObservedStoryWear::KnownCommitted(draw)
                } else if room_index == 1 {
                    ObservedStoryWear::KnownRolledBack(draw)
                } else {
                    ObservedStoryWear::KnownNoChange(NativeDgn3WearDraw {
                        weapon: 1,
                        armor: 1,
                        armor_part: None,
                    })
                };
                history.push(ObservedCombatHistory::Wear {
                    observation,
                    facts: CLOSED,
                    outcome,
                });
                p = codec
                    .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
                    .unwrap();
            }
            i += 1;
        }
    }
    assert_eq!(history.len(), 45);
    assert_eq!(p.payload().revision(), 55);
    assert_eq!(p.payload().live_assets().scope().asset_revision, 1);
    assert!(p.payload().complete_observation());
    let before = p.payload();
    let ready = codec
        .plan_terminal_ready(
            before,
            TerminalObservation {
                visit,
                role: RoleVersion {
                    owner: paid.identity().owner,
                    character: paid.identity().id,
                    revision: before.revision(),
                },
                original_end_confirmed: true,
                settlement_started: false,
                settlement_published: false,
                entered: paid.run(),
                last_story_clear_entry: None,
            },
        )
        .unwrap();
    assert_eq!(ready.payload().revision(), 56);
    assert!(ready.payload().quest_ready());
    assert_eq!(ready.payload().live_progression().total_exp(), 6604);
    assert_eq!(ready.payload().live_assets().scope().asset_revision, 1);
    assert_eq!(
        ready.payload().live_assets().gear(),
        before.live_assets().gear()
    );
    assert_eq!(ready.payload().raw_accepted_quests(), &[3145]);
    assert_eq!(
        codec
            .decode(ready.bytes(), paid.identity(), 56, entry)
            .unwrap(),
        *ready.payload()
    );
    let mut wrong = ready.bytes().to_vec();
    wrong[22] = 0;
    recalc(&mut wrong);
    assert!(codec.decode(&wrong, paid.identity(), 56, entry).is_err());
}
#[test]
fn partial_history_bad_scope_samples_crc_and_faked_ready_rejected() {
    let (admitted, paid_bytes) = candidate_with_bytes();
    let paid = admitted.paid_witness();
    let entry = admitted.paid_entry_witness();
    let codec = NativePinnedJob9StoryCombatCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let visit = admitted.visit();
    let load = ObservedCombatHistory::Load(LoadObservation {
        visit,
        original_load_confirmed: true,
    });
    let death = ObservedCombatHistory::Death {
        observation: CombatObservation {
            visit,
            placement: 402,
            template: 1,
            original_death_confirmed: true,
        },
        facts: CLOSED,
        ground: ground(visit.entry, 2),
        samples: vec![9999; 9],
    };
    let p = codec
        .prepare_observed(
            &paid_bytes,
            paid.identity(),
            entry,
            &[load.clone(), death.clone()],
        )
        .unwrap();
    assert_eq!(p.payload().revision(), 27);
    assert!(!p.payload().complete_observation());
    assert!(
        codec
            .prepare_observed(
                &paid_bytes,
                paid.identity(),
                entry,
                &[load.clone(), death.clone(), death]
            )
            .is_err()
    );
    assert!(codec.decode(p.bytes(), paid.identity(), 26, entry).is_err());
    let mut wrong = p.bytes().to_vec();
    wrong[22] = 1;
    recalc(&mut wrong);
    assert!(codec.decode(&wrong, paid.identity(), 27, entry).is_err());
    let mut xp = p.bytes().to_vec();
    xp[24] ^= 1;
    recalc(&mut xp);
    assert!(codec.decode(&xp, paid.identity(), 27, entry).is_err());
    let mut bad_crc = p.bytes().to_vec();
    bad_crc[24] ^= 1;
    assert!(codec.decode(&bad_crc, paid.identity(), 27, entry).is_err());
    let mut trailing = p.bytes().to_vec();
    trailing.insert(trailing.len() - 4, 1);
    recalc(&mut trailing);
    assert!(codec.decode(&trailing, paid.identity(), 27, entry).is_err());
    assert!(
        codec
            .plan_terminal_ready(
                p.payload(),
                TerminalObservation {
                    visit,
                    role: RoleVersion {
                        owner: paid.identity().owner,
                        character: paid.identity().id,
                        revision: 27
                    },
                    original_end_confirmed: true,
                    settlement_started: false,
                    settlement_published: false,
                    entered: paid.run(),
                    last_story_clear_entry: None
                }
            )
            .is_err()
    );
}
