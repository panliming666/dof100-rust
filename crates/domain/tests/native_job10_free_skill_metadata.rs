use dof100_domain::native_job10_free_skill_metadata::{
    JOB, LEVEL_INTERVAL, RAW_GENERAL_MAX, RAW_GROWTH, SKILLS, descriptor,
};

#[test]
fn five_original_base_branch_skills_and_exact_initial_floor() {
    assert_eq!(JOB, 10);
    assert_eq!(SKILLS, [250, 251, 252, 253, 255]);
    assert_eq!(RAW_GROWTH, [1, 0, 0, 0, 0, 0]);
    assert_eq!((RAW_GENERAL_MAX, LEVEL_INTERVAL), (1, 3));
    let original = [
        (250, 1, 1),
        (251, 10, 0),
        (252, 20, 0),
        (253, 30, 0),
        (255, 40, 0),
    ];
    for (skill, required, floor) in original {
        let d = descriptor(10, 0, skill).unwrap();
        assert_eq!(descriptor(10, 1, skill), Some(d));
        assert_eq!(d.skill(), skill);
        assert_eq!(d.canonical_branch(), 0);
        assert_eq!(d.branch_maximum(), 1);
        assert_eq!(d.required_level(), required);
        assert_eq!(d.initial_floor(), floor);
        assert_eq!(d.base_sp_cost(), 0);
        assert!(d.is_active());
        assert!(!d.uses_tp());
        assert!(d.prerequisites().is_empty());
        for level in 1..=100 {
            assert_eq!(d.natural_cap(level), Some(u8::from(level >= required)));
        }
        for invalid in [0, 101, 255] {
            assert_eq!(d.natural_cap(invalid), None);
        }
    }
}

#[test]
fn unknown_and_awakening_only_skills_are_not_described_as_base_free_skills() {
    for raw in 2..=255 {
        assert_eq!(descriptor(10, raw, 250), None);
    }
    for job in [0, 9, 11, 12, 15, 255] {
        assert_eq!(descriptor(job, 0, 250), None);
    }
    for skill in [
        0, 249, 254, 256, 257, 259, 261, 265, 268, 276, 408, 410, 65535,
    ] {
        assert_eq!(descriptor(10, 0, skill), None);
        assert_eq!(descriptor(10, 1, skill), None);
    }
}
