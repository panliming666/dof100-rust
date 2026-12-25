use dof100_domain::{
    native_early_quest_xp::{
        NativeEarlyQuestXpBoundary as B, NativeEarlyQuestXpError as E,
        NativeEarlyQuestXpFacts as Facts, native_early_quest_xp_definition,
        observe_native_early_quest_xp,
    },
    native_level_progression::{OriginalLevelXp, experience_for_level},
};

fn original_level(level: u8) -> OriginalLevelXp {
    OriginalLevelXp::restore(level, experience_for_level(level).unwrap()).unwrap()
}

fn facts(level: u8, drug: bool, contract: bool) -> Facts {
    Facts {
        job: Some(9),
        raw_grow: Some(0),
        progression: Some(original_level(level)),
        quest_drug_active: Some(drug),
        growth_contract_active: Some(contract),
    }
}

#[test]
fn exact_original_source_rows_preserve_raw_values_and_prerequisites() {
    let first = native_early_quest_xp_definition(3145).unwrap();
    let next = native_early_quest_xp_definition(4873).unwrap();
    assert_eq!(first.quest_id, 3145);
    assert_eq!((first.raw_exp, first.raw_diff), (278, 1780));
    assert!(first.required_previous.is_empty());
    assert_eq!(next.quest_id, 4873);
    assert_eq!((next.raw_exp, next.raw_diff), (103, 30));
    assert_eq!(next.required_previous, &[3145]);
    for definition in [first, next] {
        assert_eq!(
            (
                definition.minimum_level,
                definition.catalog_maximum_level,
                definition.reward_level,
                definition.epic,
                definition.ignore_reward_level,
            ),
            (1, 10_000, 1, true, false)
        );
    }
    assert_eq!(native_early_quest_xp_definition(3146), None);
    assert_eq!(native_early_quest_xp_definition(0), None);
}

#[test]
fn original_source_pre_modifier_and_independent_bonus_calculation() {
    // The following are computed source observations, not actual C34 results.
    // The quest drug and growth contract use independent bases.
    for (quest, base, drug, contract) in [(3145, 1668, 166, 333), (4873, 618, 61, 123)] {
        for level in [1, 2, 85, 94] {
            for (d, c) in [(false, false), (true, false), (false, true), (true, true)] {
                let observation = observe_native_early_quest_xp(quest, facts(level, d, c)).unwrap();
                assert_eq!(observation.current, original_level(level));
                assert_eq!(observation.pre_modifier_exp, base);
                let d = if d { drug } else { 0 };
                let c = if c { contract } else { 0 };
                assert_eq!(observation.quest_drug_increase, d);
                assert_eq!(observation.growth_contract_increase, c);
                assert_eq!(observation.after_known_modifiers_exp, base + d + c);
                assert_eq!(observation.boundary, B::CharacterCatchUpUnresolved);
            }
        }
        for level in 95..100 {
            let observation =
                observe_native_early_quest_xp(quest, facts(level, true, true)).unwrap();
            assert_eq!(observation.pre_modifier_exp, base);
            assert_eq!(observation.quest_drug_increase, 0);
            assert_eq!(observation.growth_contract_increase, contract);
            assert_eq!(observation.after_known_modifiers_exp, base + contract);
            assert_eq!(observation.boundary, B::CharacterCatchUpUnresolved);
        }
    }
}

#[test]
fn original_100_does_not_apply_character_epic_multiplier_or_modifiers() {
    for (quest, raw) in [(3145, 278), (4873, 103)] {
        let observation = observe_native_early_quest_xp(quest, facts(100, true, true)).unwrap();
        assert_eq!(observation.current, original_level(100));
        assert_eq!(observation.pre_modifier_exp, raw);
        assert_eq!(observation.quest_drug_increase, 0);
        assert_eq!(observation.growth_contract_increase, 0);
        assert_eq!(observation.after_known_modifiers_exp, raw);
        // Only an original source amount remains observable, not a character
        // award or any claim about how much account adventure EXP is credited.
        assert_eq!(observation.boundary, B::OriginalCharacterAtCap);
    }
}

#[test]
fn unknown_modifiers_or_career_fail_closed_even_if_bonus_would_not_apply() {
    for level in [2, 95, 100] {
        let known = facts(level, false, false);
        let observe = |facts| observe_native_early_quest_xp(4873, facts);
        for missing in [
            Facts { job: None, ..known },
            Facts {
                raw_grow: None,
                ..known
            },
            Facts {
                progression: None,
                ..known
            },
            Facts {
                quest_drug_active: None,
                ..known
            },
            Facts {
                growth_contract_active: None,
                ..known
            },
        ] {
            assert_eq!(observe(missing), Err(E::UnknownObservation));
        }
        for unsupported in [
            Facts {
                job: Some(10),
                ..known
            },
            Facts {
                raw_grow: Some(1),
                ..known
            },
            Facts {
                raw_grow: Some(16),
                ..known
            },
        ] {
            assert_eq!(observe(unsupported), Err(E::UnsupportedCareer));
        }
        assert_eq!(
            observe_native_early_quest_xp(3146, known),
            Err(E::UnknownQuest)
        );
    }
}
