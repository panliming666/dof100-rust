use dof100_diagnostics::display_text::{
    MAX_DISPLAY_SIZE_BYTES, SizeDecimalSeparator, format_display_size,
};

#[test]
fn original_binary_units_are_selected_before_rounding() {
    for (bytes, expected) in [
        (0, "0 B"),
        (1, "1 B"),
        (1023, "1023 B"),
        (1024, "1 KB"),
        (1_048_575, "1024 KB"),
        (1_048_576, "1 MB"),
        (1_073_741_823, "1024 MB"),
        (1_073_741_824, "1 GB"),
    ] {
        assert_eq!(
            format_display_size(bytes, SizeDecimalSeparator::Dot).as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn original_half_away_rounding_and_optional_digits() {
    for (bytes, expected) in [
        (1151, "1.12 KB"),
        (1152, "1.13 KB"),
        (1153, "1.13 KB"),
        (1280, "1.25 KB"),
        (1536, "1.5 KB"),
        (1080, "1.05 KB"),
        (1081, "1.06 KB"),
        (1_179_648, "1.13 MB"),
        (1_207_959_552, "1.13 GB"),
    ] {
        assert_eq!(
            format_display_size(bytes, SizeDecimalSeparator::Dot).as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn separator_is_explicit_without_grouping_or_redundant_zero() {
    assert_eq!(
        format_display_size(1536, SizeDecimalSeparator::Comma).as_deref(),
        Some("1,5 KB")
    );
    assert_eq!(
        format_display_size(1152, SizeDecimalSeparator::Comma).as_deref(),
        Some("1,13 KB")
    );
    assert_eq!(
        format_display_size(1024, SizeDecimalSeparator::Comma).as_deref(),
        Some("1 KB")
    );
    assert_eq!(
        format_display_size(1023, SizeDecimalSeparator::Comma).as_deref(),
        Some("1023 B")
    );
    assert_eq!(
        format_display_size(MAX_DISPLAY_SIZE_BYTES, SizeDecimalSeparator::Comma).as_deref(),
        Some("1024 GB")
    );
}

#[test]
fn finite_exact_domain_rejects_values_beyond_its_end() {
    assert_eq!(MAX_DISPLAY_SIZE_BYTES, 1_099_511_627_776);
    assert_eq!(
        format_display_size(MAX_DISPLAY_SIZE_BYTES - 1, SizeDecimalSeparator::Dot).as_deref(),
        Some("1024 GB")
    );
    assert_eq!(
        format_display_size(MAX_DISPLAY_SIZE_BYTES, SizeDecimalSeparator::Dot).as_deref(),
        Some("1024 GB")
    );
    for bytes in [MAX_DISPLAY_SIZE_BYTES + 1, u64::MAX] {
        assert_eq!(format_display_size(bytes, SizeDecimalSeparator::Dot), None);
    }
}
