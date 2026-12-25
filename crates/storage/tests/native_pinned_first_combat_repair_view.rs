use dof100_domain::{
    AccountId, NativeRealmKey,
    native_current_role_assets::NativeAssetScope,
    native_dgn3_ground_roll::{NativeDgn3GroundFacts, plan_native_dgn3_ground_roll},
    native_dgn3_starter_wear::NativeDgn3WearDraw,
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, QUEST, route,
    },
    native_early_story3145_run::{CombatObservation, LoadObservation, MoveObservation},
    native_early_story3145_terminal::{RoleVersion, TerminalObservation},
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_entry_state::NativeEntryRoleState,
    native_job9_tutorial_xp::{NativeJob9TutorialScope, TrustedJob9TutorialDeath},
    native_pinned_roster::NativePinnedRosterRequest,
    native_story::RoomPhase,
    native_tutorial::ordinary_tutorial,
};
use dof100_storage::{
    memory_native_birth::{
        MemoryNativeBirthRepository, SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed,
    },
    native_job9_story_combat_transcript::ObservedStoryWear,
    native_job9_story_run_xp_candidate::{
        NativeJob9StoryDeathFacts, NativeJob9StoryObservedEvent, NativeJob9StoryRunXpCandidate,
    },
    native_pinned_first_combat_repair_view::{
        NativeFirstCombatRepairViewError as E, quote_pinned_first_combat_repair_prices,
        quote_pinned_full_combat_repair_prices,
    },
    native_pinned_job9_first_combat_codec::{
        NativeJob9FirstCombatFacts, NativePinnedJob9FirstCombatCodec,
        ValidatedNativePinnedJob9FirstCombatPayload,
    },
    native_pinned_job9_quest_codec::NativePinnedJob9QuestCodec,
    native_pinned_job9_story_combat_codec::{
        NativePinnedJob9StoryCombatCodec, ObservedCombatHistory,
    },
    native_pinned_job9_story_entry_codec::{
        NativePinnedJob9StoryEntryCodec, TrustedNativeJob9StoryEntrance,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use std::num::NonZeroU64;

// Exact existing closed same-role synthetic route facts. This new test
// recreates the validated values without claiming a new SQL commit.
// The earlier actual v17 MySQL test f565345b separately persisted and
// restarted the same first-death wear shape (owner1, role100, rev28).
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
fn current_scope(p: &ValidatedNativePinnedJob9FirstCombatPayload) -> NativeAssetScope {
    NativeAssetScope {
        realm: p.identity().realm,
        owner: p.identity().owner,
        role: p.identity().id,
        role_revision: p.revision(),
        asset_revision: p.live_starter().scope().revision,
    }
}

fn combat_selection(p: &ValidatedNativePinnedJob9FirstCombatPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: p.identity().realm,
        owner: p.identity().owner,
        character: p.identity().id,
        expected_role_revision: p.revision(),
    }
}

fn first_combat() -> (
    ValidatedNativePinnedJob9FirstCombatPayload,
    ValidatedNativePinnedJob9FirstCombatPayload,
    ValidatedNativePinnedJob9FirstCombatPayload,
) {
    let (admitted, bytes) = candidate_with_bytes();
    let paid = admitted.paid_witness();
    let entry = admitted.paid_entry_witness();
    let codec = NativePinnedJob9FirstCombatCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let (before, _) = codec.prepare_paid(&bytes, paid, entry).unwrap();
    let load = admitted
        .plan_event(
            admitted.scope(),
            NativeJob9StoryObservedEvent::Loaded(LoadObservation {
                visit: admitted.visit(),
                original_load_confirmed: true,
            }),
        )
        .unwrap();
    let run = load.after();
    let observation = CombatObservation {
        visit: run.visit(),
        placement: 402,
        template: 1,
        original_death_confirmed: true,
    };
    let current = CurrentRoomObservation {
        entry: run.visit().entry,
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
    let actor = ActorObservation {
        entry: run.visit().entry,
        map: FIRST_MAP,
        placement: 402,
        template: 1,
    };
    let ground = plan_native_dgn3_ground_roll(
        current,
        actor,
        NativeDgn3GroundFacts {
            entry: Some(run.visit().entry),
            job: Some(9),
            raw_grow: Some(0),
            character_level: Some(2),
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
        },
        &[0; 14],
    )
    .unwrap();
    let xp = codec
        .plan_first_xp(
            &before,
            combat_selection(&before),
            run,
            observation,
            CLOSED,
            &ground,
        )
        .unwrap();
    let wear = codec
        .plan_first_wear(
            xp.after(),
            combat_selection(xp.after()),
            xp.after_run(),
            CLOSED,
            NativeDgn3WearDraw {
                weapon: 0,
                armor: 0,
                armor_part: Some(15),
            },
        )
        .unwrap();
    assert!(wear.changes_state());
    let actual = codec
        .decode(wear.after_bytes(), paid.identity(), 28, entry)
        .unwrap();
    assert_eq!(&actual, wear.after());
    (before, xp.after().clone(), actual)
}

#[test]
fn exact_first_combat_read_only_price_view_uses_current_rows_and_real_zero_gold() {
    let (before, xp, wear) = first_combat();
    for current in [&before, &xp] {
        let view =
            quote_pinned_first_combat_repair_prices(current, current_scope(current)).unwrap();
        assert_eq!(view.gold(), 0);
        assert!(view.rows().is_empty());
        assert_eq!(view.normal_total(), 0);
        assert_eq!(view.quick_total(), 0);
    }
    assert_eq!(wear.revision(), 28);
    assert_eq!(wear.live_starter().scope().revision, 1);
    assert_eq!(wear.live_progression().total_exp(), 1456);
    let unchanged = wear.clone();
    let view = quote_pinned_first_combat_repair_prices(&wear, current_scope(&wear)).unwrap();
    assert_eq!(view.scope(), current_scope(&wear));
    assert_eq!(view.gold(), 0);
    assert_eq!(view.rows().len(), 2);
    let observed: Vec<_> = view
        .rows()
        .iter()
        .map(|r| {
            (
                r.item.get(),
                r.canonical_key,
                r.current_durability,
                r.maximum_durability,
                r.normal_gold,
                r.quick_gold,
            )
        })
        .collect();
    assert_eq!(
        observed,
        vec![
            (101010912, 65547, 44, 45, 1, 1),
            (400130181, 65551, 33, 34, 1, 1),
        ]
    );
    assert_eq!(view.normal_total(), 2);
    assert_eq!(view.quick_total(), 2);
    assert!(!view.normal_affordable());
    assert!(!view.quick_affordable());
    assert_eq!(wear, unchanged);
}

#[test]
fn stale_role_asset_or_wrong_owner_cannot_quote_a_different_current_snapshot() {
    let (before, xp, wear) = first_combat();
    let unchanged = wear.clone();
    for bad in [
        current_scope(&before),
        current_scope(&xp),
        NativeAssetScope {
            asset_revision: 0,
            ..current_scope(&wear)
        },
        NativeAssetScope {
            owner: AccountId::new(2).unwrap(),
            ..current_scope(&wear)
        },
    ] {
        assert_eq!(
            quote_pinned_first_combat_repair_prices(&wear, bad),
            Err(E::WrongScope)
        );
    }
    assert_eq!(wear, unchanged);
}

fn full_ground(entry: dof100_domain::native_story::StoryEntry, level: u8) -> NativeDgn3GroundFacts {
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

#[test]
fn full_current_combat_transcript_reuses_same_price_view_and_ignores_rolled_back_wear() {
    // Same exact original closed NPD2 pure source witness; not a newly
    // persisted v19 MySQL role, combat response or settlement.
    let (admitted, paid_bytes) = candidate_with_bytes();
    let paid = admitted.paid_witness();
    let entry = admitted.paid_entry_witness();
    let codec = NativePinnedJob9StoryCombatCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let mut history = Vec::new();
    let mut p = codec
        .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
        .unwrap();
    let initial =
        quote_pinned_full_combat_repair_prices(p.payload(), p.payload().live_assets().scope())
            .unwrap();
    assert!(initial.rows().is_empty());
    let mut visit = admitted.visit();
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
                ground: full_ground(visit.entry, p.payload().live_progression().level()),
                samples,
            });
            p = codec
                .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
                .unwrap();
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
                let current = p.payload();
                let view =
                    quote_pinned_full_combat_repair_prices(current, current.live_assets().scope())
                        .unwrap();
                assert_eq!(view.gold(), 0);
                assert_eq!(view.normal_total(), 2);
                assert_eq!(view.quick_total(), 2);
                assert_eq!(current.live_assets().scope().asset_revision, 1);
            }
        }
    }
    assert_eq!(history.len(), 45);
    assert!(p.payload().complete_observation());
    let before = p.payload();
    let prior_scope = before.live_assets().scope();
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
    let current = codec
        .decode(ready.bytes(), paid.identity(), 56, entry)
        .unwrap();
    assert_eq!(current, *ready.payload());
    assert_eq!(current.live_progression().total_exp(), 6604);
    assert_eq!(current.live_assets().scope().asset_revision, 1);
    let unchanged = current.clone();
    let view =
        quote_pinned_full_combat_repair_prices(&current, current.live_assets().scope()).unwrap();
    let (_, _, first) = first_combat();
    let first_view =
        quote_pinned_first_combat_repair_prices(&first, current_scope(&first)).unwrap();
    assert_eq!(view.rows(), first_view.rows());
    assert_eq!(view.normal_total(), first_view.normal_total());
    assert_eq!(view.quick_total(), first_view.quick_total());
    assert_eq!(view.gold(), 0);
    assert!(!view.normal_affordable());
    assert!(!view.quick_affordable());
    // Ready advanced the role only, so an old role scope cannot be used.
    assert_eq!(
        quote_pinned_full_combat_repair_prices(&current, prior_scope),
        Err(E::WrongScope)
    );
    assert_eq!(current, unchanged);
}
