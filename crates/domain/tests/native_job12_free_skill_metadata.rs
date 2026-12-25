use dof100_domain::native_job12_free_skill_metadata::{
    JOB, LEVEL_INTERVAL, MINIMUM_LEVEL, RAW_GENERAL_MAX, RAW_GROWTH, SKILLS, descriptor,
};

#[test]
fn source_five_zero_cost_active_skills_have_identical_metadata() {
    assert_eq!(SKILLS, [45, 46, 47, 48, 49]);
    assert_eq!(JOB, 12);
    assert_eq!(RAW_GENERAL_MAX, 40);
    assert_eq!(RAW_GROWTH, [0, 30, 0, 0, 0, 0]);
    assert_eq!((MINIMUM_LEVEL, LEVEL_INTERVAL), (15, 5));
    for skill in SKILLS {
        let d = descriptor(12, 1, skill).unwrap();
        assert_eq!(d.skill(), skill);
        assert_eq!(d.branch(), 1);
        assert_eq!(d.branch_maximum(), 30);
        assert_eq!(d.base_sp_cost(), 0);
        assert!(d.is_active());
        assert!(!d.uses_tp());
        assert!(d.prerequisites().is_empty());
        assert_eq!(d.initial_floor(), 0);
    }
}

#[test]
fn natural_level_cap_and_nonmatching_branch_bounds() {
    for skill in SKILLS {
        let d = descriptor(12, 1, skill).unwrap();
        for (level, cap) in [
            (0, None),
            (1, Some(0)),
            (14, Some(0)),
            (15, Some(1)),
            (19, Some(1)),
            (20, Some(2)),
            (49, Some(7)),
            (50, Some(8)),
            (95, Some(17)),
            (100, Some(18)),
            (101, None),
            (255, None),
        ] {
            assert_eq!(d.natural_cap(level), cap);
        }
        for branch in [0, 2, 3, 4] {
            let other = descriptor(12, branch, skill).unwrap();
            assert_eq!(other.branch_maximum(), 0);
            for level in 1..=100 {
                assert_eq!(other.natural_cap(level), Some(0));
            }
        }
    }
    for invalid_grow in 5..=255 {
        assert_eq!(descriptor(12, invalid_grow, 45), None);
    }
    for wrong_job in [0, 9, 10, 11, 13, 15, 255] {
        assert_eq!(descriptor(wrong_job, 1, 45), None);
    }
    for wrong_skill in [0, 44, 50, 174, 191, 65535] {
        assert_eq!(descriptor(12, 1, wrong_skill), None);
    }
}
