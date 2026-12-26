use dof100_domain::native_adventure_mastery_level_display::{
    MasteryLevelDisplay, MasteryLevelDisplayError, observe_mastery_level,
};

#[test]
fn original_independent_numeric_vectors_preserve_observed_experience() {
    for (experience, level) in [
        (0, 0),
        (999_999, 0),
        (1_000_000, 1),
        (2_039_999, 1),
        (2_040_000, 2),
        (12_006_104, 10),
        (152_667_062, 50),
        (1_237_623_660, 100),
        (63_743_744_684, 200),
        (3_220_503_910_751, 300),
        (3_918_030_043_167, 304),
        (3_918_030_043_168, 305),
        (3_918_030_043_169, 305),
        (u64::MAX, 305),
    ] {
        assert_eq!(
            observe_mastery_level(Some(experience)),
            Ok(MasteryLevelDisplay {
                observed_cumulative_exp: experience,
                displayed_level: level,
            })
        );
    }
}

#[test]
fn unknown_cumulative_experience_is_not_an_observed_zero() {
    assert_eq!(
        observe_mastery_level(None),
        Err(MasteryLevelDisplayError::UnknownExperience)
    );
    assert_eq!(
        observe_mastery_level(Some(0)),
        Ok(MasteryLevelDisplay {
            observed_cumulative_exp: 0,
            displayed_level: 0,
        })
    );
}
