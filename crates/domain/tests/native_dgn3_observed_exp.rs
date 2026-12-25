use dof100_domain::{
    AccountId, CharacterId,
    content_stage::{ContentStage, ProgressionPolicy},
    native_dgn3_xp::{
        NativeDgn3ClearXpFacts, NativeDgn3KillXpFacts, NativeDgn3RoleXpFacts,
        observe_native_dgn3_clear_xp, observe_native_dgn3_kill_xp,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST, TARGET_MAP, room,
    },
    native_level_progression::{OriginalLevelXp, experience_for_level},
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

// Actual C# run51739917156/job159948199035, 28 OBS story C39 rows.
// Columns map, actor, actual Lv before/after, raw role EXP before/after.
// Actual modifier flag fields were not logged separately in that run.
type Obs = (u32, u16, u8, u8, u64, u64);
const ACTUAL: [Obs; 28] = [
    (76121, 402, 2, 2, 1248, 1456),
    (76121, 403, 2, 2, 1456, 1664),
    (76121, 404, 2, 2, 1664, 1872),
    (76121, 405, 2, 3, 1872, 2080),
    (76122, 406, 3, 3, 2080, 2266),
    (76122, 407, 3, 3, 2266, 2452),
    (76122, 408, 3, 3, 2452, 2638),
    (76122, 409, 3, 3, 2638, 2824),
    (76122, 410, 3, 3, 2824, 3010),
    (76123, 411, 3, 3, 3010, 3196),
    (76123, 412, 3, 4, 3196, 3382),
    (76123, 413, 4, 4, 3382, 3568),
    (76123, 414, 4, 4, 3568, 3754),
    (76123, 415, 4, 4, 3754, 3940),
    (76123, 416, 4, 4, 3940, 4126),
    (76123, 417, 4, 4, 4126, 4312),
    (76124, 418, 4, 4, 4312, 4498),
    (76124, 419, 4, 4, 4498, 4684),
    (76124, 420, 4, 4, 4684, 4870),
    (76124, 421, 4, 4, 4870, 5056),
    (76124, 422, 4, 4, 5056, 5242),
    (76125, 423, 4, 5, 5242, 5428),
    (76125, 424, 5, 5, 5428, 5614),
    (76125, 425, 5, 5, 5614, 5800),
    (76125, 426, 5, 5, 5800, 5986),
    (76125, 427, 5, 5, 5986, 6232),
    (76125, 428, 5, 5, 6232, 6418),
    (76126, 429, 5, 5, 6418, 6604),
];

fn entry() -> StoryEntry {
    StoryEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(3).unwrap(),
    }
}

fn observed_room(map: u32) -> CurrentRoomObservation {
    CurrentRoomObservation {
        entry: entry(),
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    }
}

fn observed_actor(map: u32, placement: u16) -> ActorObservation {
    let template = room(QUEST, DUNGEON, MAZE, map)
        .unwrap()
        .actors
        .iter()
        .find(|actor| actor.placement == placement)
        .unwrap()
        .template;
    ActorObservation {
        entry: entry(),
        map,
        placement,
        template,
    }
}

/// Source-hypothesis fixture, not an assertion that the actual oracle logged
/// these modifier flags. The observed levels/EXP are extracted independently.
fn assumed_role(progression: OriginalLevelXp) -> NativeDgn3RoleXpFacts {
    NativeDgn3RoleXpFacts {
        entry: Some(entry()),
        job: Some(9),
        raw_grow: Some(0),
        progression: Some(progression),
        difficulty: Some(0),
        opal_active: Some(false),
    }
}

#[test]
fn exact_actual_kill_trace_matches_source_under_explicit_no_bonus_hypothesis() {
    let mut previous = 1248;
    for (map, placement, before_level, after_level, before_exp, after_exp) in ACTUAL {
        assert_eq!(before_exp, previous);
        let before = OriginalLevelXp::restore(before_level, before_exp).unwrap();
        let after = OriginalLevelXp::restore(after_level, after_exp).unwrap();
        let candidate = observe_native_dgn3_kill_xp(
            observed_room(map),
            observed_actor(map, placement),
            NativeDgn3KillXpFacts {
                role: assumed_role(before),
                first_death_observed: Some(true),
                settlement_started: Some(false),
                settlement_published: Some(false),
                growth_contract_active: Some(false),
            },
        )
        .unwrap();
        assert_eq!(
            u64::from(candidate.after_known_modifiers_exp),
            after_exp - before_exp
        );
        // Test-only original cumulative arithmetic, not a real XP grant.
        assert_eq!(
            before
                .plan_verified_amount(u64::from(candidate.after_known_modifiers_exp))
                .after,
            after
        );
        assert_eq!(candidate.progression, before);
        previous = after_exp;
    }
    assert_eq!(previous, 6604);
}

#[test]
fn actual_c46_trace_matches_source_under_explicit_legacy_reward_hypothesis() {
    // Actual C46 changed only this role's EXP among these observed fields:
    // Lv5 6604 -> Lv5 7972; fatigue155, gold0, accepted[3145], completed[].
    // The original legacy reward-grade source hypothesis matches that result,
    // but no explicit Adventure/PC/perk modifier field was published in this
    // actual run. Do not promote the hypothesis into runtime authority.
    let before = OriginalLevelXp::restore(5, 6604).unwrap();
    let after = OriginalLevelXp::restore(5, 7972).unwrap();
    let candidate = observe_native_dgn3_clear_xp(
        observed_room(TARGET_MAP),
        observed_actor(TARGET_MAP, 429),
        NativeDgn3ClearXpFacts {
            role: assumed_role(before),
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
    )
    .unwrap();
    assert_eq!(candidate.ordinary_clear_basis, 1140);
    assert_eq!(
        u64::from(candidate.after_known_modifiers_exp),
        after.total_exp() - before.total_exp()
    );
    assert_eq!(candidate.progression, before);
    assert_eq!(
        before
            .plan_verified_amount(u64::from(candidate.after_known_modifiers_exp))
            .after,
        after
    );
}

const NUMERIC_STAGES: [ContentStage; 4] = [
    ContentStage::Level86,
    ContentStage::Level90,
    ContentStage::Level95,
    ContentStage::Level100,
];

fn source_clear_candidate(before: OriginalLevelXp) -> (u64, u32) {
    let candidate = observe_native_dgn3_clear_xp(
        observed_room(TARGET_MAP),
        observed_actor(TARGET_MAP, 429),
        NativeDgn3ClearXpFacts {
            role: assumed_role(before),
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
    )
    .unwrap();
    (
        u64::from(candidate.after_known_modifiers_exp),
        candidate.after_opal_basis,
    )
}

fn source_kill_amount(map: u32, placement: u16, before: OriginalLevelXp) -> u64 {
    let candidate = observe_native_dgn3_kill_xp(
        observed_room(map),
        observed_actor(map, placement),
        NativeDgn3KillXpFacts {
            role: assumed_role(before),
            first_death_observed: Some(true),
            settlement_started: Some(false),
            settlement_published: Some(false),
            growth_contract_active: Some(false),
        },
    )
    .unwrap();
    u64::from(candidate.after_known_modifiers_exp)
}

#[test]
fn numeric_stage_policies_preserve_all_actual_low_level_kill_and_clear_observations() {
    // Current CN100 experience table only. This does not establish DGN3's
    // historical availability in any earlier stage or modify an entry gate.
    for stage in NUMERIC_STAGES {
        let policy = ProgressionPolicy::new(stage);
        let mut current = OriginalLevelXp::restore(2, 1248).unwrap();
        for (map, placement, before_level, after_level, before_exp, after_exp) in ACTUAL {
            assert_eq!(
                current,
                OriginalLevelXp::restore(before_level, before_exp).unwrap()
            );
            let amount = source_kill_amount(map, placement, current);
            assert_eq!(amount, after_exp - before_exp);
            let plan = policy.plan_verified_amount(current, amount).unwrap();
            assert_eq!(plan.original, current.plan_verified_amount(amount));
            assert_eq!(plan.discarded_at_stage_cap, 0);
            current = plan.original.after;
            assert_eq!(
                current,
                OriginalLevelXp::restore(after_level, after_exp).unwrap()
            );
        }
        assert_eq!(current.total_exp(), 6604);
        let (amount, independent_basis) = source_clear_candidate(current);
        assert_eq!((amount, independent_basis), (1368, 1140));
        let plan = policy.plan_verified_amount(current, amount).unwrap();
        assert_eq!(plan.original, current.plan_verified_amount(amount));
        assert_eq!(plan.discarded_at_stage_cap, 0);
        assert_eq!(
            plan.original.after,
            OriginalLevelXp::restore(5, 7972).unwrap()
        );
    }
}

#[test]
fn prospective_kill_and_clear_amounts_obey_only_numeric_caps_at_synthetic_edges() {
    // Synthetic cap-edge states, not observed high-level DGN3 participation.
    // The source formula still sees current CN100 level and produces a
    // descriptive amount; only the separate numeric policy limits character XP.
    for stage in NUMERIC_STAGES {
        let policy = ProgressionPolicy::new(stage);
        let threshold = experience_for_level(stage.max_level()).unwrap();
        let before = OriginalLevelXp::restore(stage.max_level() - 1, threshold - 1).unwrap();
        let cap = OriginalLevelXp::restore(stage.max_level(), threshold).unwrap();
        let kill = source_kill_amount(76121, 402, before);
        let (clear, basis) = source_clear_candidate(before);
        assert_eq!((kill, clear, basis), (8, 1368, 1140));
        for amount in [kill, clear] {
            let plan = policy.plan_verified_amount(before, amount).unwrap();
            if stage == ContentStage::Level100 {
                assert_eq!(plan.original, before.plan_verified_amount(amount));
                assert_eq!(plan.original.after.total_exp(), threshold - 1 + amount);
                assert_eq!(plan.discarded_at_stage_cap, 0);
            } else {
                assert_eq!(plan.original.after, cap);
                assert_eq!(plan.original.applied_character_exp, 1);
                assert_eq!(plan.discarded_at_stage_cap, amount - 1);
            }
        }
        let capped_kill = source_kill_amount(76121, 402, cap);
        let (capped_clear, unchanged_basis) = source_clear_candidate(cap);
        assert_eq!(capped_kill, 8);
        assert_eq!(unchanged_basis, basis);
        assert_eq!(
            capped_clear,
            if stage == ContentStage::Level100 {
                0
            } else {
                1368
            }
        );
        for amount in [capped_kill, capped_clear] {
            let plan = policy.plan_verified_amount(cap, amount).unwrap();
            assert_eq!(plan.original.after, cap);
            assert_eq!(plan.original.applied_character_exp, 0);
            assert_eq!(
                plan.discarded_at_stage_cap,
                if stage == ContentStage::Level100 {
                    0
                } else {
                    amount
                }
            );
        }
    }
}
