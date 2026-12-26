use dof100_domain::native_starter_repair::repair_quote_from_observed_rule;

#[test]
fn original_independently_observed_rule_quotes_match_source_vectors() {
    // C# FullRepairPlanRegression: original rows 27601 and 101040585.
    assert_eq!(
        repair_quote_from_observed_rule(1680, 3, 45, 0, 0, false),
        Some(113)
    );
    assert_eq!(
        repair_quote_from_observed_rule(1680, 3, 45, 10, 8, false),
        Some(88)
    );
    assert_eq!(
        repair_quote_from_observed_rule(151200, 105, 48, 10, 0, false),
        Some(110800)
    );
}

#[test]
fn original_quick_multiplier_and_known_reinforcement_boundaries() {
    // Same original rule tuples and independently calculated 150% quotes.
    for (price, grade, max, current, expected) in [
        (1680, 3, 45, 0, 170),
        (1680, 3, 45, 10, 132),
        (151200, 105, 48, 10, 166200),
    ] {
        for reinforcement in [0, 8, 107] {
            assert_eq!(
                repair_quote_from_observed_rule(price, grade, max, current, reinforcement, true),
                Some(expected)
            );
        }
    }
    for quick in [false, true] {
        assert_eq!(
            repair_quote_from_observed_rule(1680, 3, 45, 45, 107, quick),
            Some(0)
        );
    }
}

#[test]
fn unsupported_input_does_not_produce_a_quote() {
    assert_eq!(
        repair_quote_from_observed_rule(1680, 3, 0, 0, 0, false),
        None
    );
    assert_eq!(
        repair_quote_from_observed_rule(1680, 3, 45, 46, 0, false),
        None
    );
    assert_eq!(
        repair_quote_from_observed_rule(1680, 3, 45, 0, 108, false),
        None
    );
    assert_eq!(
        repair_quote_from_observed_rule(u32::MAX, 3, 45, 0, 0, false),
        None
    );
    assert_eq!(
        repair_quote_from_observed_rule(1680, u32::MAX, 45, 0, 0, false),
        None
    );
    assert_eq!(
        repair_quote_from_observed_rule(i32::MAX as u32, 3, 45, 0, 0, true),
        None
    );
}
