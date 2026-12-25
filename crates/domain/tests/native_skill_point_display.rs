use dof100_domain::native_skill_point_display::{
    ObservedSpFacts, SkillPointDisplay, SkillPointDisplayError, project_sp_display,
};

fn check(
    level: u8,
    bonus: i32,
    raw_spent: i64,
    natural: u16,
    panel: u16,
    spent: u64,
    available: u16,
) {
    let observation = ObservedSpFacts {
        level,
        raw_bonus: Some(bonus),
        raw_spent: Some(raw_spent),
    };
    assert_eq!(
        project_sp_display(observation),
        Ok(SkillPointDisplay {
            natural_sp: natural,
            panel_sp: panel,
            normalized_spent: spent,
            available_sp: available,
        })
    );
    assert_eq!(observation.raw_bonus, Some(bonus));
    assert_eq!(observation.raw_spent, Some(raw_spent));
}

#[test]
fn source_natural_panel_and_available_are_independent_display_fields() {
    check(1, 0, 0, 0, 0, 0, 0);
    check(2, 0, 10, 30, 30, 10, 20);
    check(6, 0, 30, 150, 150, 30, 120);
    check(6, 20, 30, 150, 170, 30, 140);
    check(6, -20, 30, 150, 130, 30, 100);
    check(100, 0, 0, 14_670, 14_670, 0, 14_670);
}

#[test]
fn original_signed_clamps_overspent_and_observation_boundaries() {
    check(1, -1, -1, 0, 0, 0, 0);
    check(6, -150, i64::MIN, 150, 0, 0, 0);
    check(6, 0, 151, 150, 150, 151, 0);
    check(6, 0, i64::MAX, 150, 150, i64::MAX as u64, 0);
    check(100, i32::MIN, 7, 14_670, 0, 7, 0);
    check(100, i32::MAX, 1, 14_670, 65_535, 1, 65_534);
    check(100, 50_865, 65_535, 14_670, 65_535, 65_535, 0);
    check(100, 50_866, -5, 14_670, 65_535, 0, 65_535);

    let known = ObservedSpFacts {
        level: 6,
        raw_bonus: Some(0),
        raw_spent: Some(0),
    };
    for level in [0, 101, 255] {
        assert_eq!(
            project_sp_display(ObservedSpFacts { level, ..known }),
            Err(SkillPointDisplayError::InvalidLevel)
        );
    }
    assert_eq!(
        project_sp_display(ObservedSpFacts {
            raw_bonus: None,
            ..known
        }),
        Err(SkillPointDisplayError::UnknownBonus)
    );
    assert_eq!(
        project_sp_display(ObservedSpFacts {
            raw_spent: None,
            ..known
        }),
        Err(SkillPointDisplayError::UnknownSpent)
    );
}
