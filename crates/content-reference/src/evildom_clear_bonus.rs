//! Capped percentage description for a supplied synthetic clear count.
//!
//! Source: accepted C# snapshot 997f246142f4c2f593b4c1a72e39530d58e75418,
//! EvildomRun.cs blob 1a9b7d240643e4e708924b1d85dd4e75bfb632ea, line 30.
//! This independent reference does not assert equivalence to the 1.2 archive.
//! It does not count gameplay objects, determine clearance or apply damage.

/// Source percentage for a given aggregate observation: 15 per clear,
/// capped at 30. Matching on the supplied count avoids overflow.
pub const fn observed_clear_bonus_percent(observed_count: u32) -> u8 {
    match observed_count {
        0 => 0,
        1 => 15,
        _ => 30,
    }
}
