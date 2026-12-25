use dof100_domain::native_job4_free_skill_metadata::{JOB, RAW_GENERAL_MAX, SKILLS, descriptor};

#[test]
fn six_source_skill_rows_distinguish_raw_growth_and_initial_floor() {
    assert_eq!(JOB, 4);
    assert_eq!(SKILLS, [67, 68, 92, 96, 136, 257]);
    assert_eq!(RAW_GENERAL_MAX, 1);
    let expected = [
        (67, 15, false, 1, [0, 0, 0, 1, 0, 1]),
        (68, 1, false, 1, [0, 0, 0, 1, 0, 1]),
        (92, 1, false, 1, [0, 0, 0, 1, 0, 1]),
        (96, 1, false, 1, [0, 0, 0, 1, 0, 1]),
        (136, 30, true, 0, [0, 0, 0, 1, 0, 0]),
        (257, 30, true, 0, [0, 0, 0, 1, 0, 0]),
    ];
    for (id, required, active, floor, growth) in expected {
        for branch in 0..=4 {
            let d = descriptor(4, branch, id).unwrap();
            assert_eq!((d.skill(), d.branch()), (id, branch));
            assert_eq!(d.required_level(), required);
            assert_eq!(d.raw_growth(), growth);
            assert_eq!(d.is_active(), active);
            assert_eq!(d.raw_sp_costs(), &[0]);
            assert_eq!(d.level_interval(), 0);
            assert!(!d.uses_tp());
            assert!(d.prerequisites().is_empty());
            assert_eq!(d.initial_floor(), if branch == 3 { floor } else { 0 });
            assert_eq!(d.branch_maximum(), u8::from(branch == 3));
            for level in 1..=100 {
                assert_eq!(
                    d.natural_cap(level),
                    Some(u8::from(branch == 3 && level >= required))
                );
            }
            for invalid in [0, 101, 255] {
                assert_eq!(d.natural_cap(invalid), None);
            }
        }
    }
}

#[test]
fn stray_nonzero_branch_does_not_become_a_legal_career() {
    let d = descriptor(4, 3, 67).unwrap();
    assert_eq!(d.raw_growth()[5], 1);
    assert_eq!(d.initial_floor(), 1);
    assert_eq!(d.natural_cap(1), Some(0));
    assert_eq!(d.natural_cap(15), Some(1));
    for skill in SKILLS {
        for raw in 5..=255 {
            assert_eq!(descriptor(4, raw, skill), None);
        }
    }
    for job in [0, 3, 5, 6, 10, 12, 255] {
        assert_eq!(descriptor(job, 3, 67), None);
    }
    for unknown in [0, 66, 69, 91, 95, 135, 256, 258, 65535] {
        assert_eq!(descriptor(4, 3, unknown), None);
    }
}
