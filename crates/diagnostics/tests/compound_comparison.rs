use dof100_diagnostics::{
    COMPARISON_FACTOR_LIMIT, CompoundComparisonError, ExactComparisonFactor,
    compound_comparison_percentages,
};

fn exact(coefficient: i128, scale: u8) -> Result<ExactComparisonFactor, CompoundComparisonError> {
    Ok(ExactComparisonFactor { coefficient, scale })
}

#[test]
fn observed_percentages_compound_instead_of_adding() {
    assert_eq!(
        compound_comparison_percentages(true, &[20, 30, 10]),
        exact(1716, 3)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[25, -20]),
        exact(1, 0)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[-150, 20]),
        exact(-6, 1)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[-100, 20]),
        exact(0, 0)
    );
}

#[test]
fn disabled_and_empty_remain_one_without_inspecting_disabled_values() {
    assert_eq!(compound_comparison_percentages(true, &[]), exact(1, 0));
    assert_eq!(
        compound_comparison_percentages(false, &[i32::MAX; COMPARISON_FACTOR_LIMIT + 1]),
        exact(1, 0)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[0; COMPARISON_FACTOR_LIMIT]),
        exact(1, 0)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[0; COMPARISON_FACTOR_LIMIT + 1]),
        Err(CompoundComparisonError::TooManyFactors)
    );
}

#[test]
fn exact_decimal_scale_boundary_and_neutral_factor_preserve_value() {
    let expected = exact(11_494_742_132_376_223_120_464_911_401, 28);
    assert_eq!(compound_comparison_percentages(true, &[1; 14]), expected);
    let mut neutral = [1; 15];
    neutral[14] = 0;
    assert_eq!(compound_comparison_percentages(true, &neutral), expected);
    assert_eq!(
        compound_comparison_percentages(true, &[1; 15]),
        Err(CompoundComparisonError::UnrepresentableDecimal)
    );
    let mut late_zero = [1; 16];
    late_zero[15] = -100;
    assert_eq!(
        compound_comparison_percentages(true, &late_zero),
        Err(CompoundComparisonError::UnrepresentableDecimal)
    );
}

#[test]
fn coefficient_overflow_is_rejected_instead_of_rounded() {
    assert!(compound_comparison_percentages(true, &[i32::MAX; 3]).is_ok());
    assert_eq!(
        compound_comparison_percentages(true, &[i32::MAX; 4]),
        Err(CompoundComparisonError::UnrepresentableDecimal)
    );
    assert_eq!(
        compound_comparison_percentages(true, &[i32::MIN; 4]),
        Err(CompoundComparisonError::UnrepresentableDecimal)
    );
}
