use dof100_domain::native_job3_free_skill_metadata::{JOB, RAW_GROWTH, SKILLS, descriptor};

#[test]
fn original_five_skill_rows_and_branch_specific_initial_floor() {
    assert_eq!(JOB, 3);
    assert_eq!(SKILLS, [91, 93, 102, 167, 199]);
    assert_eq!(RAW_GROWTH, [0, 0, 0, 0, 1, 0]);
    let expected = [
        (91, 15, 1, 1, false, &[][..], 1),
        (93, 15, 2, 60, false, &[(43, 1)][..], 1),
        (102, 1, 0, 1, false, &[][..], 1),
        (167, 30, 1, 1, false, &[(95, 1)][..], 0),
        (199, 40, 0, 1, true, &[][..], 0),
    ];
    for (id, required, interval, max, active, prerequisites, floor) in expected {
        let d = descriptor(3, 4, id).unwrap();
        assert_eq!(d.skill(), id);
        assert_eq!(d.required_level(), required);
        assert_eq!(d.level_interval(), interval);
        assert_eq!(d.raw_general_maximum(), max);
        assert_eq!(d.is_active(), active);
        assert_eq!(d.prerequisites(), prerequisites);
        assert_eq!(d.initial_floor(), floor);
        assert_eq!(d.base_sp_cost(), 0);
        assert!(!d.uses_tp());
        for branch in 0..=5 {
            let v = descriptor(3, branch, id).unwrap();
            assert_eq!(v.branch(), branch);
            assert_eq!(v.branch_maximum(), u8::from(branch == 4));
            assert_eq!(v.initial_floor(), if branch == 4 { floor } else { 0 });
            for level in 1..=100 {
                assert_eq!(
                    v.natural_cap(level),
                    Some(u8::from(branch == 4 && level >= required))
                );
            }
            for invalid in [0, 101, 255] {
                assert_eq!(v.natural_cap(invalid), None);
            }
        }
    }
}

#[test]
fn original_branch_maximum_and_granted_rank_are_not_general_maximum() {
    let d = descriptor(3, 4, 93).unwrap();
    assert_eq!(d.raw_general_maximum(), 60);
    assert_eq!(d.branch_maximum(), 1);
    assert_eq!(d.initial_floor(), 1);
    assert_eq!(d.natural_cap(1), Some(0));
    assert_eq!(d.natural_cap(15), Some(1));
    assert_eq!(d.natural_cap(100), Some(1));
    assert_eq!(descriptor(3, 0, 93).unwrap().natural_cap(100), Some(0));
    for raw in 6..=255 {
        assert_eq!(descriptor(3, raw, 93), None);
    }
    for wrong_job in [0, 2, 4, 6, 10, 12, 255] {
        assert_eq!(descriptor(wrong_job, 4, 93), None);
    }
    for unknown in [0, 43, 90, 92, 94, 95, 101, 103, 65535] {
        assert_eq!(descriptor(3, 4, unknown), None);
    }
}
