use dof100_domain::native_job1_free_skill_metadata::{
    JOB, RAW_GENERAL_MAX, RAW_GROWTH, SKILLS, descriptor,
};

#[test]
fn original_empty_required_and_explicit_one_share_effective_threshold_only() {
    assert_eq!(JOB, 1);
    assert_eq!(SKILLS, [32, 33, 73]);
    assert_eq!(RAW_GROWTH, [0, 0, 0, 1, 0, 0]);
    assert_eq!(RAW_GENERAL_MAX, 1);
    assert!(descriptor(1, 3, 32).unwrap().raw_required().is_empty());
    for skill in [33, 73] {
        assert_eq!(descriptor(1, 3, skill).unwrap().raw_required(), &[1]);
    }
    for skill in SKILLS {
        let d = descriptor(1, 3, skill).unwrap();
        assert_eq!(d.required_level(), 1);
        assert_eq!(d.level_interval(), 0);
        assert_eq!(d.raw_sp_costs(), &[0]);
        assert!(!d.is_active());
        assert!(!d.uses_tp());
        assert!(d.prerequisites().is_empty());
        assert_eq!(d.initial_floor(), 1);
        assert_eq!(d.natural_cap(1), Some(1));
    }
}

#[test]
fn original_natural_level_caps_and_legal_branches() {
    for skill in SKILLS {
        for branch in 0..=4 {
            let d = descriptor(1, branch, skill).unwrap();
            assert_eq!((d.skill(), d.branch()), (skill, branch));
            assert_eq!(d.branch_maximum(), u8::from(branch == 3));
            assert_eq!(d.initial_floor(), u8::from(branch == 3));
            assert_eq!(d.required_level(), 1);
            for level in 1..=100 {
                assert_eq!(d.natural_cap(level), Some(u8::from(branch == 3)));
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
        for raw in 5..=255 {
            assert_eq!(descriptor(1, raw, skill), None);
        }
    }
    for job in [0, 2, 4, 7, 8, 10, 12, 255] {
        assert_eq!(descriptor(job, 3, 32), None);
    }
    for unknown in [0, 31, 34, 72, 74, 65535] {
        assert_eq!(descriptor(1, 3, unknown), None);
    }
}
