//! Scalar arithmetic only, no mission, activity, or accepted fact.
use dof100_domain::battle_pass::{CappedCountObservation, observe_capped_count};

#[test]
fn source_capped_count_is_unchanged_at_threshold() {
    use CappedCountObservation::*;
    for (current, required, increment, expected) in [
        (
            0,
            10,
            1,
            Different {
                capped_count: 1,
                at_numeric_threshold: false,
            },
        ),
        (
            9,
            10,
            1,
            Different {
                capped_count: 10,
                at_numeric_threshold: true,
            },
        ),
        (
            9,
            10,
            100,
            Different {
                capped_count: 10,
                at_numeric_threshold: true,
            },
        ),
        (10, 10, 1, Unchanged),
        (
            i32::MAX - 1,
            i32::MAX,
            i32::MAX,
            Different {
                capped_count: i32::MAX,
                at_numeric_threshold: true,
            },
        ),
        (i32::MAX, i32::MAX, i32::MAX, Unchanged),
    ] {
        assert_eq!(
            observe_capped_count(current, required, increment),
            Some(expected)
        );
    }
    // Both synthetic Ready values are possible input metadata; the source
    // no-op has no replacement threshold value, including an inconsistent false.
    for synthetic_ready in [false, true] {
        let observation = observe_capped_count(10, 10, 1).unwrap();
        let resulting_bit = match observation {
            Unchanged => synthetic_ready,
            Different {
                at_numeric_threshold,
                ..
            } => at_numeric_threshold,
        };
        assert_eq!(resulting_bit, synthetic_ready);
    }
    for (current, required, increment) in [(-1, 10, 1), (0, 0, 1), (11, 10, 1), (0, 10, 0)] {
        assert!(observe_capped_count(current, required, increment).is_none());
    }
}
