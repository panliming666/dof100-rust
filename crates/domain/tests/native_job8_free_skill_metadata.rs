use dof100_domain::native_job8_free_skill_metadata::{
    JOB, RAW_GENERAL_MAX, RAW_GROWTH, REQUIRED_LEVEL, SKILLS, descriptor,
};

#[test]
fn original_four_skill_rows_preserve_active_flag_and_raw_intervals() {
    assert_eq!(JOB, 8);
    assert_eq!(SKILLS, [88, 89, 91, 132]);
    assert_eq!(RAW_GROWTH, [0, 0, 0, 0, 0, 1]);
    assert_eq!((RAW_GENERAL_MAX, REQUIRED_LEVEL), (1, 1));
    let expected = [
        (88, 0, false),
        (89, 3, true),
        (91, 1, false),
        (132, 0, false),
    ];
    for (skill, interval, active) in expected {
        for branch in 0..=5 {
            let d = descriptor(8, branch, skill).unwrap();
            assert_eq!((d.skill(), d.branch()), (skill, branch));
            assert_eq!(d.level_interval(), interval);
            assert_eq!(d.is_active(), active);
            assert_eq!(d.raw_sp_costs(), &[0]);
            assert!(!d.uses_tp());
            assert!(d.prerequisites().is_empty());
            assert_eq!(d.branch_maximum(), u8::from(branch == 5));
            assert_eq!(d.initial_floor(), u8::from(branch == 5));
            for level in 1..=100 {
                assert_eq!(d.natural_cap(level), Some(u8::from(branch == 5)));
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
    }
}

#[test]
fn original_sixth_branch_is_legal_but_others_and_awakening_remain_distinct() {
    for skill in SKILLS {
        let d = descriptor(8, 5, skill).unwrap();
        assert_eq!(d.initial_floor(), 1);
        assert_eq!(d.natural_cap(1), Some(1));
        for raw in 6..=255 {
            assert_eq!(descriptor(8, raw, skill), None);
        }
    }
    for job in [0, 3, 4, 5, 6, 7, 9, 10, 12, 255] {
        assert_eq!(descriptor(job, 5, 89), None);
    }
    for unknown in [0, 87, 90, 92, 131, 133, 65535] {
        assert_eq!(descriptor(8, 5, unknown), None);
    }
}
