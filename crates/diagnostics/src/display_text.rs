//! Pure display formatting for already supplied text or numbers.
//!
//! These utilities do not read, redact or integrate with any output.

use std::borrow::Cow;

const DISPLAY_LIMIT: usize = 1800;

/// Return the original valid Unicode text when it fits in 1800 UTF-16 units.
/// Otherwise keep its longest whole-scalar prefix within that budget and
/// append the original ellipsis U+2026. The ellipsis may bring the returned
/// length to 1801 UTF-16 units.
///
/// Equivalent to the accepted C# clipping helper for well-formed UTF-16.
/// Invalid UTF-16 is outside the Rust `&str` input model. This is deliberately
/// not grapheme-cluster clipping.
pub fn clip_display_text(text: &str) -> Cow<'_, str> {
    let mut units = 0;
    for (offset, scalar) in text.char_indices() {
        units += scalar.len_utf16();
        if units > DISPLAY_LIMIT {
            return Cow::Owned(format!("{}…", &text[..offset]));
        }
    }
    Cow::Borrowed(text)
}

/// Conservative exact size formatting range for this display-only helper,
/// not an original file-size or storage limit.
pub const MAX_DISPLAY_SIZE_BYTES: u64 = 1 << 40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SizeDecimalSeparator {
    Dot,
    Comma,
}

/// Format an already supplied nonnegative byte count using the accepted
/// C# BackupStore.FormatSize binary unit thresholds and `0.##` appearance.
/// Source: accepted C# blob 67aa9c308f6cb178381599a8f11f899247cede85,
/// lines 91–98; rounding follows the documented [.NET custom formats].
///
/// [.NET custom formats]: https://learn.microsoft.com/en-us/dotnet/standard/base-types/custom-numeric-format-strings
/// Units are selected before rounding; halves round away from zero and
/// redundant fractional zeros disappear. The desired decimal separator is
/// explicit, not inferred from an ambient locale. Only the finite exact
/// range up to 1 TiB is supported; this is not a reader or backup operation.
pub fn format_display_size(bytes: u64, decimal_separator: SizeDecimalSeparator) -> Option<String> {
    if bytes > MAX_DISPLAY_SIZE_BYTES {
        return None;
    }
    let (divisor, unit) = match bytes {
        1_073_741_824.. => (1_073_741_824_u64, "GB"),
        1_048_576.. => (1_048_576, "MB"),
        1_024.. => (1_024, "KB"),
        _ => return Some(format!("{bytes} B")),
    };
    // All accepted byte counts and power-of-two ratios are exact in binary64.
    // In this finite size range, integer hundredths also avoid any
    // intermediate decimal-string rounding and preserve positive half ties.
    let divisor = u128::from(divisor);
    let hundredths = (u128::from(bytes) * 100 + divisor / 2) / divisor;
    let whole = hundredths / 100;
    let fraction = hundredths % 100;
    let separator = match decimal_separator {
        SizeDecimalSeparator::Dot => '.',
        SizeDecimalSeparator::Comma => ',',
    };
    Some(match fraction {
        0 => format!("{whole} {unit}"),
        value if value % 10 == 0 => format!("{whole}{separator}{} {unit}", value / 10),
        value => format!("{whole}{separator}{value:02} {unit}"),
    })
}
