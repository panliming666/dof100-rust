use dof100_domain::native_job6_free_skill_metadata::{
    JOB, RAW_GENERAL_MAX, RAW_GROWTH, SKILLS, descriptor,
};

#[test]
fn source_granted_floor_is_distinct_from_natural_cap_and_prerequisites() {
    assert_eq!(JOB, 6);
    assert_eq!(SKILLS, [261, 262, 263, 273]);
    assert_eq!(RAW_GROWTH, [0, 0, 1, 0, 0, 0]);
    assert_eq!(RAW_GENERAL_MAX, 1);
    let d = descriptor(6, 2, 261).unwrap();
    assert_eq!(d.skill(), 261);
    assert_eq!(d.branch(), 2);
    assert_eq!(d.required_level(), 15);
    assert_eq!(d.level_interval(), 0);
    assert_eq!(d.initial_floor(), 1);
    assert_eq!(d.natural_cap(1), Some(0));
    assert_eq!(d.natural_cap(14), Some(0));
    assert_eq!(d.natural_cap(15), Some(1));
    assert!(!d.is_active());
    assert!(d.prerequisites().is_empty());
    for skill in [262, 263, 273] {
        let d = descriptor(6, 2, skill).unwrap();
        assert_eq!(d.required_level(), 35);
        assert_eq!(d.level_interval(), 2);
        assert_eq!(d.initial_floor(), 0);
        assert!(d.is_active());
        assert_eq!(d.prerequisites(), &[(37, 1)]);
        assert_eq!(d.natural_cap(34), Some(0));
        assert_eq!(d.natural_cap(35), Some(1));
    }
}

#[test]
fn all_natural_levels_and_base_branches_preserve_exact_descriptor() {
    for skill in SKILLS {
        for branch in 0..=4 {
            let d = descriptor(6, branch, skill).unwrap();
            assert_eq!((d.skill(), d.branch()), (skill, branch));
            assert_eq!(d.base_sp_cost(), 0);
            assert!(!d.uses_tp());
            assert_eq!(d.branch_maximum(), u8::from(branch == 2));
            assert_eq!(d.initial_floor(), u8::from(branch == 2 && skill == 261));
            let required = if skill == 261 { 15 } else { 35 };
            for level in 1..=100 {
                assert_eq!(
                    d.natural_cap(level),
                    Some(u8::from(branch == 2 && level >= required))
                );
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
    }
    for wrong_job in [0, 5, 7, 10, 12, 255] {
        assert_eq!(descriptor(wrong_job, 2, 261), None);
    }
    for raw in 5..=255 {
        assert_eq!(descriptor(6, raw, 261), None);
    }
    for unknown in [0, 37, 260, 264, 272, 274, 65535] {
        assert_eq!(descriptor(6, 2, unknown), None);
    }
}
