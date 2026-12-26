use dof100_domain::native_observed_gitee_experience::{
    ObservedGiteeExperienceEstimate, estimate_observed_gitee_experience,
};

fn estimate(basis: u32, multiplier: u32, penalty: u8, kind: u8, event: u8) -> (u32, u32) {
    let ObservedGiteeExperienceEstimate {
        before_event,
        after_event,
    } = estimate_observed_gitee_experience(basis, multiplier, penalty, kind, event).unwrap();
    (before_event, after_event)
}

#[test]
fn observed_csharp_numeric_examples_truncate_once_before_type() {
    assert_eq!(estimate(256, 260, 100, 0, 1), (665, 665));
    assert_eq!(estimate(256, 260, 100, 3, 1), (2660, 2660));
    for (kind, expected) in [(0, 332), (1, 664), (2, 996), (3, 1328)] {
        assert_eq!(estimate(256, 130, 100, kind, 1), (expected, expected));
    }
    assert_eq!(estimate(101, 130, 112, 0, 1), (147, 147));
    assert_eq!(estimate(1000, 130, 20, 2, 1), (780, 780));
    assert_eq!(estimate(256, 260, 100, 2, 2), (1995, 3990));
}

#[test]
fn zero_multiplier_and_nonzero_minimum_preserve_original_order() {
    assert_eq!(estimate(1, 1, 5, 3, 1), (4, 4));
    assert_eq!(estimate(256, 0, 100, 2, 100), (0, 0));
    assert_eq!(estimate(1, 1, 1, 0, 100), (1, 100));
}

#[test]
fn raw_type_and_event_saturate_independently_without_wrap() {
    let max = u32::MAX;
    assert_eq!(estimate(max, 200, 100, 3, 100), (max, max));
    assert_eq!(estimate(max, max, 112, 0, 1), (max, max));
    assert_eq!(estimate(2_147_483_648, 100, 100, 1, 1), (max, max));
    assert_eq!(
        estimate(2_147_483_648, 100, 100, 0, 2),
        (2_147_483_648, max)
    );
}

#[test]
fn unsupported_numeric_domain_is_not_an_estimate() {
    for args in [
        (0, 100, 100, 0, 1),
        (1, 100, 0, 0, 1),
        (1, 100, 113, 0, 1),
        (1, 100, 100, 4, 1),
        (1, 100, 100, 0, 0),
        (1, 100, 100, 0, 101),
        (1, 0, 100, 0, 0),
    ] {
        assert_eq!(
            estimate_observed_gitee_experience(args.0, args.1, args.2, args.3, args.4),
            None
        );
    }
}
