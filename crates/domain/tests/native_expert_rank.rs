use dof100_domain::native_expert_rank::{
    NativeExpertRankDifference as D, NativeExpertRankError as E, observe_native_expert_rank,
};

#[test]
fn exact_original_thresholds_and_character_level_caps() {
    // Independent source-derived boundary table:
    // Lv20..29 cap rank2/133, and each next ten levels release two ranks
    // until the final rank11 at Lv70. Reaching a ceiling does not grant EXP.
    for (level, limit, exp_cap) in [
        (20, 2, 133),
        (29, 2, 133),
        (30, 4, 359),
        (39, 4, 359),
        (40, 6, 585),
        (49, 6, 585),
        (50, 8, 811),
        (59, 8, 811),
        (60, 10, 1067),
        (69, 10, 1067),
        (70, 11, 1195),
        (100, 11, 1195),
    ] {
        for profession in 1..=4 {
            let empty = observe_native_expert_rank(profession, level, 1, 0).unwrap();
            assert_eq!(
                (empty.rank_limit, empty.local_earning_cap),
                (limit, exp_cap)
            );
            assert_eq!((empty.computed_rank, empty.retained_rank), (1, 1));
            assert_eq!(empty.difference, D::Unchanged);
            let full = observe_native_expert_rank(profession, level, 1, exp_cap).unwrap();
            assert_eq!(full.computed_rank, limit);
            assert_eq!(full.difference, D::HigherComputed);
        }
    }
    for (threshold, expected) in [
        (20, 2),
        (133, 3),
        (246, 4),
        (359, 5),
        (472, 6),
        (585, 7),
        (698, 8),
        (811, 9),
        (939, 10),
        (1067, 11),
        (1195, 11),
    ] {
        let before = observe_native_expert_rank(1, 100, 1, threshold - 1).unwrap();
        let at = observe_native_expert_rank(1, 100, 1, threshold).unwrap();
        assert_eq!(at.computed_rank, expected);
        assert_eq!(
            before.computed_rank,
            if threshold == 1195 { 11 } else { expected - 1 }
        );
    }
}

#[test]
fn all_original_level_and_experience_values_match_independent_piecewise_reference() {
    for level in 20..=100 {
        let (limit, cap) = match level {
            20..=29 => (2, 133),
            30..=39 => (4, 359),
            40..=49 => (6, 585),
            50..=59 => (8, 811),
            60..=69 => (10, 1067),
            _ => (11, 1195),
        };
        for exp in 0..=1195 {
            let original_rank = match exp {
                0..=19 => 1,
                20..=132 => 2,
                133..=245 => 3,
                246..=358 => 4,
                359..=471 => 5,
                472..=584 => 6,
                585..=697 => 7,
                698..=810 => 8,
                811..=938 => 9,
                939..=1066 => 10,
                _ => 11,
            };
            let computed = original_rank.min(limit);
            // The formula is shared by all four known original professions.
            for profession in 1..=4 {
                let view = observe_native_expert_rank(profession, level, 1, exp).unwrap();
                assert_eq!(
                    (view.rank_limit, view.local_earning_cap, view.computed_rank),
                    (limit, cap, computed)
                );
            }
        }
    }
}

#[test]
fn source_rank_release_and_saved_higher_rank_remain_descriptive_only() {
    // Same already earned EXP can release a rank at a character level
    // threshold; neither observation increases EXP or modifies a machine.
    let at29 = observe_native_expert_rank(2, 29, 2, 133).unwrap();
    let at30 = observe_native_expert_rank(2, 30, 2, 133).unwrap();
    assert_eq!((at29.computed_rank, at29.difference), (2, D::Unchanged));
    assert_eq!(
        (at30.computed_rank, at30.difference),
        (3, D::HigherComputed)
    );
    // Source RefreshRank returns false before its other side effects when
    // computed rank is below the saved rank. Never propose a downgrade.
    let higher_saved = observe_native_expert_rank(3, 20, 11, 0).unwrap();
    assert_eq!(
        (higher_saved.computed_rank, higher_saved.retained_rank),
        (1, 11)
    );
    assert_eq!(higher_saved.difference, D::SavedAboveComputed);
    // Existing EXP above the local earning cap is not a new grant or a
    // reason to truncate it in a read-only formula.
    let above_local = observe_native_expert_rank(4, 20, 2, 1195).unwrap();
    assert_eq!(
        (above_local.local_earning_cap, above_local.computed_rank),
        (133, 2)
    );
    assert_eq!(above_local.difference, D::Unchanged);
}

#[test]
fn unknown_profession_or_invalid_numeric_observation_is_rejected() {
    for profession in [0, 5, 255] {
        assert_eq!(
            observe_native_expert_rank(profession, 20, 1, 0),
            Err(E::UnknownProfession)
        );
    }
    for level in [0, 1, 19, 101, 255] {
        assert_eq!(
            observe_native_expert_rank(1, level, 1, 0),
            Err(E::InvalidCharacterLevel)
        );
    }
    for rank in [0, 12, 255] {
        assert_eq!(
            observe_native_expert_rank(1, 20, rank, 0),
            Err(E::InvalidSavedRank)
        );
    }
    for exp in [i32::MIN, -1, 1196, i32::MAX] {
        assert_eq!(
            observe_native_expert_rank(1, 20, 1, exp),
            Err(E::InvalidEarnedExperience)
        );
    }
}
