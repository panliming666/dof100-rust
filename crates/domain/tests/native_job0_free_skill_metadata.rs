use dof100_domain::native_job0_free_skill_metadata::{JOB, RAW_GENERAL_MAX, SKILLS, descriptor};

#[test]
fn five_original_cross_branch_skill_rows_and_level_caps() {
    assert_eq!(JOB, 0);
    assert_eq!(SKILLS, [10, 37, 56, 94, 248]);
    assert_eq!(RAW_GENERAL_MAX, 1);
    let expected = [
        (10, 15, 3, [0, 0, 0, 1, 0, 1], [0, 0, 0, 0, 0, 0]),
        (37, 1, 0, [0, 1, 0, 0, 0, 1], [0, 1, 0, 0, 0, 0]),
        (56, 1, 0, [0, 0, 0, 1, 0, 1], [0, 0, 0, 1, 0, 0]),
        (94, 1, 0, [0, 1, 0, 0, 0, 1], [0, 1, 0, 0, 0, 0]),
        (248, 15, 1, [0, 0, 0, 1, 0, 1], [0, 0, 0, 0, 0, 0]),
    ];
    for (id, required, interval, growth, floors) in expected {
        for branch in 0..=5 {
            let d = descriptor(0, branch, id).unwrap();
            assert_eq!((d.skill(), d.branch()), (id, branch));
            assert_eq!(d.raw_growth(), growth);
            assert_eq!(d.branch_maximum(), growth[usize::from(branch)]);
            assert_eq!(d.initial_floor(), floors[usize::from(branch)]);
            assert_eq!(d.required_level(), required);
            assert_eq!(d.level_interval(), interval);
            assert_eq!(d.raw_sp_costs(), &[0]);
            assert!(!d.is_active());
            assert!(!d.uses_tp());
            assert!(d.prerequisites().is_empty());
            for level in 1..=100 {
                let cap = if level >= required {
                    growth[usize::from(branch)]
                } else {
                    0
                };
                assert_eq!(d.natural_cap(level), Some(cap));
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
    }
}

#[test]
fn legal_sixth_branch_has_no_initial_floor_for_this_skill_group() {
    for skill in SKILLS {
        let d = descriptor(0, 5, skill).unwrap();
        assert_eq!(d.branch_maximum(), 1);
        assert_eq!(d.natural_cap(100), Some(1));
        assert_eq!(d.initial_floor(), 0);
        for raw in 6..=255 {
            assert_eq!(descriptor(0, raw, skill), None);
        }
    }
    for job in [1, 3, 4, 5, 6, 10, 12, 255] {
        assert_eq!(descriptor(job, 5, 37), None);
    }
    for unknown in [0, 9, 11, 36, 38, 55, 57, 93, 95, 247, 249, 65535] {
        assert_eq!(descriptor(0, 5, unknown), None);
    }
}
