use dof100_domain::native_pet_form_metadata::{
    ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS, OriginalPetExperienceDisplay,
    original_pet_experience_display,
};

fn display(level: u8, level_floor: u32, next: Option<u32>) -> Option<OriginalPetExperienceDisplay> {
    Some(OriginalPetExperienceDisplay {
        level,
        level_floor,
        next_level_threshold: next,
    })
}

#[test]
fn bobi_cumulative_experience_matches_original_confirmed_levels() {
    const BOBI: u32 = 100330838;
    for (exp, level, floor, next) in [
        (0, 1, 0, Some(2)),
        (1, 1, 0, Some(2)),
        (2, 2, 2, Some(5)),
        (4, 2, 2, Some(5)),
        (5, 3, 5, Some(9)),
        (314, 19, 283, Some(315)),
        (315, 20, 315, None),
        (u32::MAX, 20, 315, None),
    ] {
        assert_eq!(
            original_pet_experience_display(BOBI, exp),
            display(level, floor, next)
        );
    }
}

#[test]
fn each_bobi_threshold_changes_level_exactly_at_boundary() {
    const BOBI: u32 = 100330838;
    let thresholds = &ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS[..19];
    for (index, &threshold) in thresholds.iter().enumerate() {
        let level = u8::try_from(index + 2).unwrap();
        let prior_floor = index.checked_sub(1).map_or(0, |prior| thresholds[prior]);
        assert_eq!(
            original_pet_experience_display(BOBI, threshold - 1),
            display(level - 1, prior_floor, Some(threshold))
        );
        assert_eq!(
            original_pet_experience_display(BOBI, threshold),
            display(level, threshold, thresholds.get(index + 1).copied())
        );
    }
}

#[test]
fn original_start_and_max_boundaries_do_not_infer_form_change_or_extra_levels() {
    // Original current form 63001 starts at level 20.
    assert_eq!(original_pet_experience_display(63001, 314), None);
    assert_eq!(
        original_pet_experience_display(63001, 315),
        display(20, 315, Some(350))
    );
    assert_eq!(
        original_pet_experience_display(63001, 350),
        display(21, 350, Some(388))
    );
    // Known original non-egg 63008 caps at 50 despite six trailing table values.
    assert_eq!(
        original_pet_experience_display(63008, 3293),
        display(49, 3049, Some(3294))
    );
    assert_eq!(
        original_pet_experience_display(63008, 3294),
        display(50, 3294, None)
    );
    assert_eq!(
        original_pet_experience_display(63008, 5579),
        display(50, 3294, None)
    );
}

#[test]
fn egg_unknown_form_and_unknown_maximum_do_not_produce_a_display() {
    for template in [100330837, 63120, 0, 24, u32::MAX] {
        for exp in [0, 2, 315, u32::MAX] {
            assert_eq!(original_pet_experience_display(template, exp), None);
        }
    }
}
