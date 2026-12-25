use dof100_domain::native_job5_free_skill_metadata::{
    JOB, RAW_GENERAL_MAX, RAW_GROWTH, REQUIRED_LEVEL, SKILLS, descriptor,
};

#[test]
fn raw_cost_vector_is_not_flattened_to_free_for_unreachable_ranks() {
    assert_eq!(JOB, 5);
    assert_eq!(SKILLS, [55, 100]);
    assert_eq!(RAW_GROWTH, [0, 1, 0, 0, 0, 0]);
    assert_eq!((RAW_GENERAL_MAX, REQUIRED_LEVEL), (1, 1));
    let a = descriptor(5, 1, 55).unwrap();
    let b = descriptor(5, 1, 100).unwrap();
    assert_eq!(a.raw_sp_costs(), &[0]);
    assert_eq!(b.raw_sp_costs(), &[0, 15]);
    assert_eq!((a.level_interval(), b.level_interval()), (0, 2));
    for d in [a, b] {
        assert_eq!(d.branch_maximum(), 1);
        assert_eq!(d.initial_floor(), 1);
        assert_eq!(d.natural_cap(1), Some(1));
        assert_eq!(d.natural_cap(100), Some(1));
        assert!(!d.is_active());
        assert!(!d.uses_tp());
        assert!(d.prerequisites().is_empty());
    }
}

#[test]
fn exact_legal_branch_and_natural_cap_bounds() {
    for skill in SKILLS {
        for branch in 0..=4 {
            let d = descriptor(5, branch, skill).unwrap();
            assert_eq!((d.skill(), d.branch()), (skill, branch));
            assert_eq!(d.branch_maximum(), u8::from(branch == 1));
            assert_eq!(d.initial_floor(), u8::from(branch == 1));
            for level in 1..=100 {
                assert_eq!(d.natural_cap(level), Some(u8::from(branch == 1)));
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
    }
    for raw in 5..=255 {
        assert_eq!(descriptor(5, raw, 55), None);
    }
    for job in [0, 4, 6, 10, 12, 255] {
        assert_eq!(descriptor(job, 1, 55), None);
    }
    for unknown in [0, 54, 56, 99, 101, 65535] {
        assert_eq!(descriptor(5, 1, unknown), None);
    }
}
