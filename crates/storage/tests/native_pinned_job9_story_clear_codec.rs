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
        run: NonZeroU64::new(639_337_942_332_072_449).unwrap(),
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

use dof100_domain::native_dgn3_xp::{NativeDgn3ClearXpFacts, NativeDgn3RoleXpFacts};
use dof100_storage::{
    native_pinned_job9_story_clear_codec::{
        NativePinnedJob9StoryClearCodec, ORIGINAL_LV5_ORDINARY_CARD_IDS,
        ObservedOrdinaryClearEffects, ObservedOrdinaryFrozenRound, ObservedOrdinaryStoryClear,
    },
    native_pinned_job9_story_combat_codec::PreparedNativePinnedJob9StoryCombat,
};
fn complete_prior() -> (
    PreparedNativePinnedJob9StoryCombat,
    NativeEntryRoleState,
    dof100_domain::native_early_story3145_run::RoomVisit,
) {
    let (admitted, paid_bytes) = candidate_with_bytes();
    let paid = admitted.paid_witness();
    let entry = admitted.paid_entry_witness();
    let codec = NativePinnedJob9StoryCombatCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let mut history = Vec::new();
    let mut p = codec
        .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
        .unwrap();
    let mut visit = admitted.visit();
    for (n, room) in route(QUEST, DUNGEON, MAZE).unwrap().iter().enumerate() {
        if n > 0 {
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
        for (j, actor) in room.actors.iter().filter(|a| a.hostile).enumerate() {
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
            if j == 0 {
                history.push(ObservedCombatHistory::Wear {
                    observation,
                    facts: CLOSED,
                    outcome: ObservedStoryWear::KnownNoChange(NativeDgn3WearDraw {
                        weapon: 1,
                        armor: 1,
                        armor_part: None,
                    }),
                });
                p = codec
                    .prepare_observed(&paid_bytes, paid.identity(), entry, &history)
                    .unwrap();
            }
        }
    }
    let before = p.payload();
    assert_eq!(before.live_progression().total_exp(), 6604);
    let observed = TerminalObservation {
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
    };
    (
        codec.plan_terminal_ready(before, observed).unwrap(),
        entry.clone(),
        visit,
    )
}
fn clear_observed(
    prior: &PreparedNativePinnedJob9StoryCombat,
    visit: dof100_domain::native_early_story3145_run::RoomVisit,
    free: u32,
    paid: u32,
    gold: u32,
) -> ObservedOrdinaryStoryClear {
    let current = prior.payload();
    let role = RoleVersion {
        owner: current.identity().owner,
        character: current.identity().id,
        revision: current.revision(),
    };
    let entered = current.paid_witness().run();
    ObservedOrdinaryStoryClear {
        terminal: TerminalObservation {
            visit,
            role,
            original_end_confirmed: true,
            settlement_started: true,
            settlement_published: false,
            entered,
            last_story_clear_entry: None,
        },
        facts: NativeDgn3ClearXpFacts {
            role: NativeDgn3RoleXpFacts {
                entry: Some(visit.entry),
                job: Some(9),
                raw_grow: Some(0),
                progression: Some(current.live_progression()),
                difficulty: Some(0),
                opal_active: Some(false),
            },
            settlement_started: Some(true),
            settlement_published: Some(false),
            story_end_confirmed: Some(true),
            adventure_level: Some(1),
            reward_grade: Some(true),
            black_diamond: Some(false),
            summer_clear_elixir: Some(false),
            assault_potion_active: Some(false),
            joann_bonus: Some(false),
        },
        effects: ObservedOrdinaryClearEffects {
            complete_account_unchanged_candidate: Some(true),
            quest_title_or_pet_side_effects_possible: Some(false),
            activity_or_recommended_side_effects_possible: Some(false),
            adventure_refresh_due: Some(false),
        },
        round: ObservedOrdinaryFrozenRound {
            entry: visit.entry,
            entered_utc_ticks: entered,
            role,
            pre_level: 5,
            observed_free_item: free,
            observed_paid_item: paid,
            observed_gold: gold,
            frozen_round_confirmed: Some(true),
            ordinary_solo_confirmed: Some(true),
            inactive_mod_rules: Some(true),
            ordinary_paid_card_enabled: Some(true),
        },
    }
}
#[test]
fn actual_source_pool_and_distinct_observed_rounds_clear_candidate() {
    use std::collections::BTreeSet;
    assert_eq!(
        ORIGINAL_LV5_ORDINARY_CARD_IDS
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .len(),
        414
    );
    for id in [400290164, 400150177, 27800, 35903, 17201] {
        assert!(ORIGINAL_LV5_ORDINARY_CARD_IDS.contains(&id));
    }
    let (prior, entry, visit) = complete_prior();
    let p = prior.payload();
    let codec = NativePinnedJob9StoryClearCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let observed = clear_observed(&prior, visit, 400290164, 400150177, 975);
    let a = codec
        .prepare_clear(prior.bytes(), p, &entry, observed)
        .unwrap();
    let current = a.payload();
    assert_eq!(current.revision(), p.revision() + 1);
    assert_eq!(current.live_progression().total_exp(), 7972);
    assert_eq!(current.live_progression().level(), 5);
    assert_eq!(current.live_progression().natural_points().sp, 120);
    assert_eq!(current.live_assets().gear(), p.live_assets().gear());
    assert_eq!(
        current.live_assets().scope().asset_revision,
        p.live_assets().scope().asset_revision
    );
    assert_eq!(current.live_assets().gold(), 0);
    assert_eq!(current.raw_accepted_quests(), &[3145]);
    assert!(current.raw_completed_quests().is_empty());
    assert!(current.quest_ready());
    assert_eq!(current.pending_free_card().item, 400290164);
    assert_eq!(current.pending_free_card().gold, 975);
    assert_eq!(current.story_clear_entry().get(), 639_337_942_332_072_449);
    assert_eq!(a.observed_frozen_round(), observed.round);
    assert_eq!(
        codec
            .decode(a.bytes(), p.identity(), current.revision(), &entry)
            .unwrap(),
        *current
    );
    // A different independently observed paid round is not persisted.
    let mut paid_only = observed;
    paid_only.round.observed_paid_item = 35903;
    let same = codec
        .prepare_clear(prior.bytes(), p, &entry, paid_only)
        .unwrap();
    assert_eq!(same.bytes(), a.bytes());
    let distinct = codec
        .prepare_clear(
            prior.bytes(),
            p,
            &entry,
            clear_observed(&prior, visit, 27800, 35903, 1038),
        )
        .unwrap();
    assert_ne!(distinct.bytes(), a.bytes());
    assert_eq!(distinct.payload().pending_free_card().gold, 1038);
}
#[test]
fn unknown_source_duplicate_scope_and_recomputed_invalid_corruption_rejected() {
    let (prior, entry, visit) = complete_prior();
    let p = prior.payload();
    let codec = NativePinnedJob9StoryClearCodec::new(NonZeroU64::MIN, PROFILE).unwrap();
    let valid = clear_observed(&prior, visit, 17201, 400150177, 893);
    let a = codec
        .prepare_clear(prior.bytes(), p, &entry, valid)
        .unwrap();
    let mut bad = valid;
    bad.effects.complete_account_unchanged_candidate = None;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.effects.activity_or_recommended_side_effects_possible = Some(true);
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.round.inactive_mod_rules = None;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.round.observed_free_item = 100270550;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.round.observed_paid_item = 0;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.round.observed_gold = 1151;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.facts.reward_grade = None;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.terminal.settlement_published = true;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.terminal.last_story_clear_entry = Some(valid.terminal.entered);
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    bad = valid;
    bad.round.entered_utc_ticks = NonZeroU64::MIN;
    assert!(codec.prepare_clear(prior.bytes(), p, &entry, bad).is_err());
    let rev = a.payload().revision();
    assert!(
        codec
            .decode(a.bytes(), p.identity(), rev - 1, &entry)
            .is_err()
    );
    // Header: 4+2+8+8+1+8=31, then exact two u64 entry markers.
    for offset in [23usize, 31, 39, 47, 51] {
        let mut corrupt = a.bytes().to_vec();
        corrupt[offset] ^= 0xff;
        recalc(&mut corrupt);
        if offset == 47 {
            corrupt[47..51].copy_from_slice(&100270550u32.to_le_bytes());
            recalc(&mut corrupt);
        }
        if offset == 51 {
            corrupt[51..55].copy_from_slice(&1151u32.to_le_bytes());
            recalc(&mut corrupt);
        }
        assert!(codec.decode(&corrupt, p.identity(), rev, &entry).is_err());
    }
    let mut trailing = a.bytes().to_vec();
    trailing.insert(trailing.len() - 4, 0);
    recalc(&mut trailing);
    assert!(codec.decode(&trailing, p.identity(), rev, &entry).is_err());
}
