use dof100_domain::{
    AccountId, CharacterId,
    native_dgn3_xp::{
        NativeDgn3ClearXpFacts as ClearFacts, NativeDgn3KillXpFacts as KillFacts,
        NativeDgn3RoleXpFacts as RoleFacts, NativeDgn3XpError as E, observe_native_dgn3_clear_xp,
        observe_native_dgn3_kill_xp,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, ObservationError,
        QUEST, TARGET_MAP, route,
    },
    native_level_progression::{OriginalLevelXp, experience_for_level},
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

fn entry() -> StoryEntry {
    StoryEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(3).unwrap(),
    }
}

fn current(map: u32) -> CurrentRoomObservation {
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

fn actor(map: u32, placement: u16, template: u32) -> ActorObservation {
    ActorObservation {
        entry: entry(),
        map,
        placement,
        template,
    }
}

fn xp(level: u8) -> OriginalLevelXp {
    OriginalLevelXp::restore(level, experience_for_level(level).unwrap()).unwrap()
}

fn role(level: u8) -> RoleFacts {
    RoleFacts {
        entry: Some(entry()),
        job: Some(9),
        raw_grow: Some(0),
        progression: Some(xp(level)),
        difficulty: Some(0),
        opal_active: Some(false),
    }
}

fn kill_facts(level: u8) -> KillFacts {
    KillFacts {
        role: role(level),
        first_death_observed: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        growth_contract_active: Some(false),
    }
}

fn clear_facts(level: u8) -> ClearFacts {
    ClearFacts {
        role: role(level),
        settlement_started: Some(true),
        settlement_published: Some(false),
        story_end_confirmed: Some(true),
        adventure_level: Some(1),
        reward_grade: Some(false),
        black_diamond: Some(false),
        summer_clear_elixir: Some(false),
        assault_potion_active: Some(false),
        joann_bonus: Some(false),
    }
}

#[test]
fn all_28_source_enemies_use_actual_runtime_override_not_old_gzip() {
    let mut count = 0;
    for room in route(QUEST, DUNGEON, MAZE).unwrap() {
        for placed in room.actors {
            let result = observe_native_dgn3_kill_xp(
                current(room.map),
                actor(room.map, placed.placement, placed.template),
                kill_facts(2),
            );
            if !placed.hostile {
                assert_eq!(placed.placement, 430);
                assert_eq!(result, Err(E::Observation(ObservationError::NonHostile)));
                continue;
            }
            count += 1;
            let observed = result.unwrap();
            assert_eq!(observed.actor, *placed);
            assert_eq!(observed.progression, xp(2));
            if placed.placement == 427 {
                assert_eq!(
                    (
                        placed.level,
                        observed.monster_table_basis,
                        observed.after_normal_difficulty,
                        observed.after_level_penalty,
                        observed.pre_modifier_exp,
                    ),
                    (5, 95, 123, 137, 274)
                );
            } else {
                assert_eq!(
                    (
                        placed.level,
                        observed.monster_table_basis,
                        observed.after_normal_difficulty,
                        observed.after_level_penalty,
                        observed.pre_modifier_exp,
                    ),
                    (3, 72, 93, 104, 208)
                );
            }
            assert_eq!(
                observed.after_known_modifiers_exp,
                observed.pre_modifier_exp
            );
        }
    }
    assert_eq!(count, 28);
}

#[test]
fn staged_truncation_and_bonus_order_match_current_original_formula() {
    let first = current(FIRST_MAP);
    let a = actor(FIRST_MAP, 402, 1);
    for (level, expected) in [
        (1, 208),
        (2, 208),
        (3, 186),
        (6, 186),
        (7, 138),
        (8, 92),
        (9, 36),
        (10, 8),
        (99, 8),
    ] {
        let observed = observe_native_dgn3_kill_xp(first, a, kill_facts(level)).unwrap();
        assert_eq!(observed.pre_modifier_exp, expected);
    }
    let fifth = current(76125);
    let a5 = actor(76125, 427, 1);
    for (level, expected) in [
        (1, 246),
        (2, 274),
        (4, 274),
        (5, 246),
        (8, 246),
        (9, 184),
        (10, 122),
        (11, 48),
        (12, 12),
        (99, 12),
    ] {
        let observed = observe_native_dgn3_kill_xp(fifth, a5, kill_facts(level)).unwrap();
        assert_eq!(observed.pre_modifier_exp, expected);
    }
    let mut both = kill_facts(2);
    both.role.opal_active = Some(true);
    both.growth_contract_active = Some(true);
    let observed = observe_native_dgn3_kill_xp(first, a, both).unwrap();
    assert_eq!(observed.after_opal_exp, 416);
    assert_eq!(observed.growth_contract_increase, 83);
    assert_eq!(observed.after_known_modifiers_exp, 499);
    both.role.progression = Some(xp(100));
    let cap = observe_native_dgn3_kill_xp(first, a, both).unwrap();
    assert_eq!(cap.after_opal_exp, 16);
    assert_eq!(cap.growth_contract_increase, 0);
    assert!(cap.original_character_at_cap);
    // This observed amount is not a character EXP award.
    assert_eq!(cap.after_known_modifiers_exp, 16);
}

#[test]
fn ordinary_final_clear_has_separate_exact_basis_and_modifier_order() {
    let end = current(TARGET_MAP);
    let boss = actor(TARGET_MAP, 429, 107000903);
    let mut facts = clear_facts(3);
    let base = observe_native_dgn3_clear_xp(end, boss, facts).unwrap();
    assert_eq!(
        (
            base.clear_table_basis,
            base.after_normal_difficulty,
            base.ordinary_clear_basis,
            base.after_opal_basis,
            base.after_adventure_exp,
            base.after_premium_exp,
            base.after_known_modifiers_exp,
        ),
        (293, 380, 1140, 1140, 1140, 1140, 1140)
    );
    facts.reward_grade = Some(true);
    let premium = observe_native_dgn3_clear_xp(end, boss, facts).unwrap();
    assert_eq!(premium.after_known_modifiers_exp, 1368);

    facts.role.opal_active = Some(true);
    facts.adventure_level = Some(2);
    facts.black_diamond = Some(true);
    facts.summer_clear_elixir = Some(true);
    facts.assault_potion_active = Some(true);
    facts.joann_bonus = Some(true);
    let boosted = observe_native_dgn3_clear_xp(end, boss, facts).unwrap();
    assert_eq!(boosted.after_opal_basis, 2280);
    assert_eq!(boosted.after_adventure_exp, 2508);
    assert_eq!(boosted.after_premium_exp, 3135);
    // floor(3135*3*3/2)*2, not compounded premium rates.
    assert_eq!(boosted.after_known_modifiers_exp, 28214);
    facts.role.progression = Some(xp(100));
    let cap = observe_native_dgn3_clear_xp(end, boss, facts).unwrap();
    assert_eq!(cap.after_opal_basis, 2280);
    assert_eq!(cap.after_known_modifiers_exp, 0);
}

#[test]
fn rejects_incomplete_or_wrong_event_context_without_claiming_an_award() {
    let first = current(FIRST_MAP);
    let a = actor(FIRST_MAP, 402, 1);
    let mut wrong = kill_facts(2);
    wrong.role.opal_active = None;
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::UnknownFacts)
    );
    wrong = kill_facts(2);
    wrong.growth_contract_active = None;
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::UnknownFacts)
    );
    wrong = kill_facts(2);
    wrong.role.difficulty = Some(1);
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::UnsupportedDifficulty)
    );
    wrong = kill_facts(2);
    wrong.role.entry = Some(StoryEntry {
        stamp: NonZeroU64::new(4).unwrap(),
        ..entry()
    });
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::WrongEntry)
    );
    wrong = kill_facts(2);
    wrong.first_death_observed = Some(false);
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::UnverifiedDeath)
    );
    wrong = kill_facts(2);
    wrong.settlement_published = Some(true);
    assert_eq!(
        observe_native_dgn3_kill_xp(first, a, wrong),
        Err(E::UnverifiedDeath)
    );

    assert_eq!(
        observe_native_dgn3_clear_xp(first, a, clear_facts(2)),
        Err(E::UnverifiedClear)
    );
    let end = current(TARGET_MAP);
    let boss = actor(TARGET_MAP, 429, 107000903);
    let mut clear = clear_facts(3);
    clear.adventure_level = None;
    assert_eq!(
        observe_native_dgn3_clear_xp(end, boss, clear),
        Err(E::UnknownFacts)
    );
    clear = clear_facts(3);
    clear.adventure_level = Some(41);
    assert_eq!(
        observe_native_dgn3_clear_xp(end, boss, clear),
        Err(E::InvalidAdventureLevel)
    );
    clear = clear_facts(3);
    clear.black_diamond = None;
    assert_eq!(
        observe_native_dgn3_clear_xp(end, boss, clear),
        Err(E::UnknownFacts)
    );
    clear = clear_facts(3);
    clear.story_end_confirmed = Some(false);
    assert_eq!(
        observe_native_dgn3_clear_xp(end, boss, clear),
        Err(E::UnverifiedClear)
    );
    clear = clear_facts(3);
    clear.settlement_published = Some(true);
    assert_eq!(
        observe_native_dgn3_clear_xp(end, boss, clear),
        Err(E::UnverifiedClear)
    );
}
