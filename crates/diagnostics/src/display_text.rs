//! Clip already-processed display text without splitting a Unicode scalar.
//!
//! This is a string-only utility, not a reader, redactor or output integration.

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
