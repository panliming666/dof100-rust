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
fn candidate() -> NativeJob9StoryRunXpCandidate {
    candidate_with_bytes().0
}
const NO_BONUS: NativeJob9StoryDeathFacts = NativeJob9StoryDeathFacts {
    opal_active: Some(false),
    growth_contract_active: Some(false),
    settlement_started: Some(false),
    settlement_published: Some(false),
};
fn loaded(c: &NativeJob9StoryRunXpCandidate) -> Obs {
    Obs::Loaded(LoadObservation {
        visit: c.visit(),
        original_load_confirmed: true,
    })
}
fn moved(c: &NativeJob9StoryRunXpCandidate, map: u32) -> Obs {
    Obs::Move(MoveObservation {
        from: c.visit(),
        to_map: map,
        original_move_confirmed: true,
    })
}
fn death(c: &NativeJob9StoryRunXpCandidate, placement: u16, template: u32) -> Obs {
    Obs::Death {
        observation: CombatObservation {
            visit: c.visit(),
            placement,
            template,
            original_death_confirmed: true,
        },
        facts: NO_BONUS,
    }
}
#[test]
fn paid_witness_to_28_observed_deaths_projects_exact_trace_without_role_write() {
    let start = candidate();
    let mut current = start.clone();
    let expected = [
        1456, 1664, 1872, 2080, 2266, 2452, 2638, 2824, 3010, 3196, 3382, 3568, 3754, 3940, 4126,
        4312, 4498, 4684, 4870, 5056, 5242, 5428, 5614, 5800, 5986, 6232, 6418, 6604,
    ];
    let mut idx = 0;
    for room in route(QUEST, DUNGEON, MAZE).unwrap() {
        if current.visit().map != room.map {
            let plan = current
                .plan_event(current.scope(), moved(&current, room.map))
                .unwrap();
            assert!(plan.changes_observation());
            assert!(plan.xp_projection().is_none());
            current = plan.after().clone();
            assert!(!current.loaded());
        }
        current = current
            .plan_event(current.scope(), loaded(&current))
            .unwrap()
            .after()
            .clone();
        let replay = current
            .plan_event(current.scope(), loaded(&current))
            .unwrap();
        assert!(!replay.changes_observation());
        for actor in room.actors {
            let event = death(&current, actor.placement, actor.template);
            if !actor.hostile {
                assert!(current.plan_event(current.scope(), event).is_err());
                continue;
            }
            let plan = current.plan_event(current.scope(), event).unwrap();
            assert_eq!(plan.before(), &current);
            assert!(plan.changes_observation());
            assert_eq!(
                plan.xp_projection().unwrap().after.total_exp(),
                expected[idx]
            );
            idx += 1;
            current = plan.after().clone();
            let duplicate = current.plan_event(current.scope(), event).unwrap();
            assert!(!duplicate.changes_observation());
            assert!(duplicate.xp_projection().is_none());
        }
        assert!(current.current_enemy_set_observed());
    }
    assert_eq!(idx, 28);
    assert_eq!(
        (
            current.projected_xp().level(),
            current.projected_xp().total_exp()
        ),
        (5, 6604)
    );
    assert_eq!(current.scope().observation_revision, 39); // six loads, five moves, 28 unique deaths
    assert_eq!(current.paid_witness(), start.paid_witness());
    assert_eq!(current.paid_entry_witness(), start.paid_entry_witness());
    assert_eq!(start.projected_xp().total_exp(), 1248);
    assert_eq!(
        current
            .paid_witness()
            .quest()
            .live_progression()
            .total_exp(),
        1248
    );
    assert_eq!(current.paid_witness().revision(), 26);
    assert_eq!(current.paid_entry_witness().fatigue().remaining(), 155);
}
#[test]
fn visit_scope_dedup_unknown_modifiers_and_source_door_fail_closed() {
    let fresh = candidate();
    assert!(
        fresh
            .plan_event(fresh.scope(), death(&fresh, 402, 1))
            .is_err()
    );
    assert!(
        fresh
            .plan_event(fresh.scope(), moved(&fresh, 76122))
            .is_err()
    );
    let mut c = fresh
        .plan_event(fresh.scope(), loaded(&fresh))
        .unwrap()
        .after()
        .clone();
    let scope = c.scope();
    for facts in [
        NativeJob9StoryDeathFacts {
            opal_active: None,
            ..NO_BONUS
        },
        NativeJob9StoryDeathFacts {
            growth_contract_active: Some(true),
            ..NO_BONUS
        },
        NativeJob9StoryDeathFacts {
            settlement_started: Some(true),
            ..NO_BONUS
        },
        NativeJob9StoryDeathFacts {
            settlement_published: None,
            ..NO_BONUS
        },
    ] {
        let obs = CombatObservation {
            visit: c.visit(),
            placement: 402,
            template: 1,
            original_death_confirmed: true,
        };
        assert!(
            c.plan_event(
                scope,
                Obs::Death {
                    observation: obs,
                    facts
                }
            )
            .is_err()
        );
    }
    assert!(c.plan_event(scope, death(&c, 402, 2)).is_err());
    assert!(c.plan_event(scope, moved(&c, 76123)).is_err());
    let event = death(&c, 402, 1);
    c = c.plan_event(scope, event).unwrap().after().clone();
    assert!(c.plan_event(scope, event).is_err()); // stale observer revision
    assert_eq!(c.projected_xp().total_exp(), 1456);
    c = c
        .plan_event(c.scope(), moved(&c, 76122))
        .unwrap()
        .after()
        .clone();
    c = c.plan_event(c.scope(), loaded(&c)).unwrap().after().clone();
    c = c
        .plan_event(c.scope(), moved(&c, 76121))
        .unwrap()
        .after()
        .clone();
    c = c.plan_event(c.scope(), loaded(&c)).unwrap().after().clone();
    assert_eq!(c.observed_placements(76121).collect::<Vec<_>>(), [402]);
    assert!(c.plan_event(c.scope(), event).is_err()); // stale old visit
    let duplicate = c.plan_event(c.scope(), death(&c, 402, 1)).unwrap();
    assert!(!duplicate.changes_observation());
    assert!(duplicate.xp_projection().is_none());
    assert_eq!(duplicate.after().projected_xp().total_exp(), 1456);
    let wrong =
        dof100_storage::native_job9_story_run_xp_candidate::NativeJob9StoryProjectionScope {
            owner: AccountId::new(2).unwrap(),
            ..c.scope()
        };
    assert!(c.plan_event(wrong, death(&c, 403, 1)).is_err());
    assert_eq!(
        c.plan_event(c.scope(), death(&c, 403, 1))
            .unwrap()
            .after()
            .projected_xp()
            .total_exp(),
        1664
    );
}

mod first_combat {
    use super::*;
    use dof100_domain::{
        native_birth_item_ledger::BirthEquipmentPosition,
        native_dgn3_ground_roll::{
            NativeDgn3GroundFacts, NativeDgn3GroundRollCandidate, plan_native_dgn3_ground_roll,
        },
        native_dgn3_starter_wear::NativeDgn3WearDraw,
        native_early_story3145::{ActorObservation, CurrentRoomObservation, FIRST_MAP},
        native_story::RoomPhase,
    };
    use dof100_storage::native_pinned_job9_first_combat_codec::{
        NativeJob9FirstCombatFacts, NativeJob9FirstCombatPhase as Phase,
        NativePinnedJob9FirstCombatCodec as Codec, NativePinnedJob9FirstCombatError as E,
        ValidatedNativePinnedJob9FirstCombatPayload as Payload,
    };

    const CLOSED: NativeJob9FirstCombatFacts = NativeJob9FirstCombatFacts {
        death: NO_BONUS,
        activity_side_effects_possible: Some(false),
        adventure_refresh_due: Some(false),
        festival_refresh_due: Some(false),
        pending_account_callback: Some(false),
        pet_or_other_quest_side_effects_possible: Some(false),
        repair_contract_active: Some(false),
        broken_equipment: Some(false),
        special_run_active: Some(false),
    };
    const MISS: [u64; 9] = [986, 60, 50, 850, 830, 830, 830, 830, 830];

    fn selected(p: &Payload) -> NativePinnedLiveSelection {
        NativePinnedLiveSelection {
            realm: p.identity().realm,
            owner: p.identity().owner,
            character: p.identity().id,
            expected_role_revision: p.revision(),
        }
    }

    fn event(run: &NativeJob9StoryRunXpCandidate) -> CombatObservation {
        CombatObservation {
            visit: run.visit(),
            placement: 402,
            template: 1,
            original_death_confirmed: true,
        }
    }

    fn ground(
        run: &NativeJob9StoryRunXpCandidate,
        actor: CombatObservation,
        tape: &[u64],
    ) -> NativeDgn3GroundRollCandidate {
        let entry = actor.visit.entry;
        let room = CurrentRoomObservation {
            entry,
            quest: QUEST,
            dungeon: DUNGEON,
            maze: MAZE,
            map: FIRST_MAP,
            phase: RoomPhase::Loaded,
            selected: true,
            ordinary_story: true,
            active_eligible_quest: true,
            completed_quest: false,
        };
        let facts = NativeDgn3GroundFacts {
            entry: Some(entry),
            job: Some(9),
            raw_grow: Some(0),
            character_level: Some(run.projected_xp().level()),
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
        plan_native_dgn3_ground_roll(
            room,
            ActorObservation {
                entry,
                map: FIRST_MAP,
                placement: actor.placement,
                template: actor.template,
            },
            facts,
            tape,
        )
        .unwrap()
    }

    fn fixture() -> (Codec, Payload, Vec<u8>, NativeJob9StoryRunXpCandidate) {
        let (run, paid_bytes) = candidate_with_bytes();
        let codec = Codec::new(NonZeroU64::MIN, PROFILE).unwrap();
        let (paid, bytes) = codec
            .prepare_paid(&paid_bytes, run.paid_witness(), run.paid_entry_witness())
            .unwrap();
        let loaded = run.plan_event(run.scope(), loaded(&run)).unwrap();
        (codec, paid, bytes, loaded.after().clone())
    }

    fn decode(codec: &Codec, bytes: &[u8], expected: &Payload) -> Payload {
        codec
            .decode(
                bytes,
                expected.identity(),
                expected.revision(),
                expected.paid_entry_witness(),
            )
            .unwrap()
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
    fn first_xp_then_independent_real_wear_candidate_and_exact_codec() {
        let (codec, paid, bytes, loaded) = fixture();
        assert_eq!(decode(&codec, &bytes, &paid), paid);
        assert_eq!(paid.phase(), Phase::Paid);
        assert_eq!(paid.revision(), 26);
        assert_eq!(paid.live_progression().total_exp(), 1248);
        let event = event(&loaded);
        let loot = ground(&loaded, event, &[0; 14]);
        assert!(!loot.drops().is_empty());
        let xp = codec
            .plan_first_xp(&paid, selected(&paid), &loaded, event, CLOSED, &loot)
            .unwrap();
        assert_eq!(xp.before(), &paid);
        assert_eq!(xp.before_bytes(), bytes);
        assert_eq!(xp.after().phase(), Phase::XpCommitted);
        assert_eq!(xp.after().revision(), 27);
        assert_eq!(xp.progression().applied_character_exp, 208);
        assert_eq!(xp.after().live_progression().total_exp(), 1456);
        assert_eq!(xp.after().live_progression().level(), 2);
        assert_eq!(xp.after().live_starter(), paid.live_starter());
        assert_eq!(xp.after().current_skills(), paid.current_skills());
        assert_eq!(xp.after().live_gold(), 0);
        assert_eq!(xp.after().raw_accepted_quests(), &[3145]);
        assert!(!xp.after().quest_ready());
        assert_eq!(decode(&codec, xp.after_bytes(), xp.after()), *xp.after());
        assert_eq!(
            xp.after_run()
                .observed_placements(FIRST_MAP)
                .collect::<Vec<_>>(),
            vec![402]
        );

        let draw = NativeDgn3WearDraw {
            weapon: 0,
            armor: 0,
            armor_part: Some(15),
        };
        let wear = codec
            .plan_first_wear(
                xp.after(),
                selected(xp.after()),
                xp.after_run(),
                CLOSED,
                draw,
            )
            .unwrap();
        assert_eq!(wear.before(), xp.after());
        assert_eq!(wear.before_bytes(), xp.after_bytes());
        assert!(wear.changes_state());
        assert_eq!(wear.after().phase(), Phase::WearCommitted);
        assert_eq!(wear.after().revision(), 28);
        assert_eq!(wear.after().live_starter().scope().revision, 1);
        assert_eq!(
            wear.after().live_progression(),
            xp.after().live_progression()
        );
        for (old, now) in paid
            .live_starter()
            .instances()
            .iter()
            .zip(wear.after().live_starter().instances())
        {
            let BirthEquipmentPosition::Worn(slot) = old.position else {
                panic!("closed starter positions")
            };
            let expected =
                old.current_durability - u16::from(matches!(slot.internal_slot(), 11 | 15));
            assert_eq!(
                *now,
                dof100_domain::native_birth_item_ledger::BirthEquipmentInstance {
                    current_durability: expected,
                    ..*old
                }
            );
        }
        assert_eq!(wear.after().paid_witness(), paid.paid_witness());
        assert_eq!(wear.after().paid_entry_witness(), paid.paid_entry_witness());
        assert_eq!(
            decode(&codec, wear.after_bytes(), wear.after()),
            *wear.after()
        );
        assert_eq!(paid.live_starter().scope().revision, 0);
        assert_eq!(xp.after().live_starter().scope().revision, 0);
        assert_eq!(wear.after().live_gold(), 0);
        assert_eq!(wear.after().current_skills(), paid.current_skills());
        assert_eq!(
            codec.plan_first_wear(
                wear.after(),
                selected(wear.after()),
                xp.after_run(),
                CLOSED,
                draw
            ),
            Err(E::WrongPhase)
        );
    }

    #[test]
    fn first_wear_without_change_keeps_xp_and_revision_exact() {
        let (codec, paid, _, loaded) = fixture();
        let event = event(&loaded);
        let loot = ground(&loaded, event, &MISS);
        assert!(loot.drops().is_empty());
        let xp = codec
            .plan_first_xp(&paid, selected(&paid), &loaded, event, CLOSED, &loot)
            .unwrap();
        let miss = NativeDgn3WearDraw {
            weapon: 1,
            armor: 1,
            armor_part: None,
        };
        let plan = codec
            .plan_first_wear(
                xp.after(),
                selected(xp.after()),
                xp.after_run(),
                CLOSED,
                miss,
            )
            .unwrap();
        assert!(!plan.changes_state());
        assert_eq!(plan.before(), plan.after());
        assert_eq!(plan.before_bytes(), plan.after_bytes());
        assert_eq!(plan.after().revision(), 27);
        assert_eq!(plan.after().live_starter().scope().revision, 0);
        assert_eq!(plan.after().live_progression().total_exp(), 1456);
        assert_eq!(
            codec.plan_first_wear(&paid, selected(&paid), &loaded, CLOSED, miss),
            Err(E::WrongPhase)
        );
        assert_eq!(
            codec.plan_first_xp(
                xp.after(),
                selected(xp.after()),
                xp.after_run(),
                event,
                CLOSED,
                &loot
            ),
            Err(E::WrongPhase)
        );
    }

    #[test]
    fn reject_wrong_scope_ground_actor_and_unknown_source_effects() {
        let (codec, paid, _, loaded) = fixture();
        let event = event(&loaded);
        let loot = ground(&loaded, event, &MISS);
        assert_eq!(
            codec.plan_first_xp(
                &paid,
                NativePinnedLiveSelection {
                    expected_role_revision: 25,
                    ..selected(&paid)
                },
                &loaded,
                event,
                CLOSED,
                &loot
            ),
            Err(E::WrongScope)
        );
        assert_eq!(
            codec.plan_first_xp(
                &paid,
                selected(&paid),
                &loaded,
                event,
                NativeJob9FirstCombatFacts {
                    adventure_refresh_due: None,
                    ..CLOSED
                },
                &loot
            ),
            Err(E::UnknownEffects)
        );
        let bad_actor = CombatObservation {
            placement: 403,
            ..event
        };
        let bad_loot = ground(&loaded, bad_actor, &MISS);
        assert_eq!(
            codec.plan_first_xp(&paid, selected(&paid), &loaded, bad_actor, CLOSED, &loot),
            Err(E::UnsupportedSource)
        );
        assert_eq!(
            codec.plan_first_xp(&paid, selected(&paid), &loaded, event, CLOSED, &bad_loot),
            Err(E::GroundMismatch)
        );
        let not_loaded =
            NativeJob9StoryRunXpCandidate::new(paid.paid_witness(), paid.paid_entry_witness())
                .unwrap();
        assert_eq!(
            codec.plan_first_xp(&paid, selected(&paid), &not_loaded, event, CLOSED, &loot),
            Err(E::WrongScope)
        );
        let xp = codec
            .plan_first_xp(&paid, selected(&paid), &loaded, event, CLOSED, &loot)
            .unwrap();
        let draw = NativeDgn3WearDraw {
            weapon: 0,
            armor: 1,
            armor_part: None,
        };
        assert_eq!(
            codec.plan_first_wear(xp.after(), selected(xp.after()), &loaded, CLOSED, draw),
            Err(E::WrongScope)
        );
        assert_eq!(
            codec.plan_first_wear(
                xp.after(),
                selected(xp.after()),
                xp.after_run(),
                CLOSED,
                NativeDgn3WearDraw { weapon: 12, ..draw }
            ),
            Err(E::Wear)
        );
    }

    #[test]
    fn bounded_canonical_current_fields_reject_tamper_and_wrong_entry() {
        let (codec, paid, bytes, loaded) = fixture();
        let event = event(&loaded);
        let loot = ground(&loaded, event, &MISS);
        let xp = codec
            .plan_first_xp(&paid, selected(&paid), &loaded, event, CLOSED, &loot)
            .unwrap();
        let wear = codec
            .plan_first_wear(
                xp.after(),
                selected(xp.after()),
                xp.after_run(),
                CLOSED,
                NativeDgn3WearDraw {
                    weapon: 0,
                    armor: 1,
                    armor_part: None,
                },
            )
            .unwrap();
        let p = wear.after();
        let good = wear.after_bytes();
        let n = u32::from_le_bytes(good[34..38].try_into().unwrap()) as usize;
        for offset in [
            0,
            4,
            6,
            14,
            22,
            23,
            31,
            34,
            38,
            38 + n,
            39 + n,
            good.len() - 7,
        ] {
            let mut bad = good.to_vec();
            bad[offset] ^= 1;
            repair_crc(&mut bad);
            assert!(
                codec
                    .decode(&bad, p.identity(), p.revision(), p.paid_entry_witness())
                    .is_err(),
                "offset {offset}"
            );
        }
        let mut bad = good.to_vec();
        bad.push(0);
        assert!(
            codec
                .decode(&bad, p.identity(), p.revision(), p.paid_entry_witness())
                .is_err()
        );
        assert!(
            codec
                .decode(
                    &good[..good.len() - 1],
                    p.identity(),
                    p.revision(),
                    p.paid_entry_witness()
                )
                .is_err()
        );
        assert!(
            codec
                .decode(good, p.identity(), 27, p.paid_entry_witness())
                .is_err()
        );
        let wrong_entry =
            NativeEntryRoleState::from_birth(paid.paid_witness().quest().birth().profile());
        assert!(
            codec
                .decode(good, p.identity(), p.revision(), &wrong_entry)
                .is_err()
        );
        let wrong_generation = Codec::new(NonZeroU64::new(2).unwrap(), PROFILE).unwrap();
        assert!(
            wrong_generation
                .decode(good, p.identity(), p.revision(), p.paid_entry_witness())
                .is_err()
        );
        // Old source codec is unchanged and rejects new current payloads.
        let old = NativePinnedJob9StoryEntryCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
        assert!(old.decode(&bytes, paid.identity(), 26).is_err());
    }
}
