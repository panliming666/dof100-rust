//! Single-rarity numeric contributions from the accepted C# snapshot.
//!
//! Source: C# 997f246, `GrowthDungeons.WornFame.cs` blob
//! f7730e5efe8b6a33bcfb72c6ae9604e9355febc8, lines 115 and 122.
//! This module does not assert equivalence to the separate 1.2 archive.
//! The respective category and rarity are supplied as synthetic inputs.
//! No category validation, equipment state, or role total is derived here.

/// Numeric contribution for an already specified talisman rarity.
/// Negative observations are outside this closed input domain.
pub fn talisman_rarity_fame(rarity: i32) -> Option<i32> {
    match rarity {
        ..=-1 => None,
        0 => Some(40),
        1 => Some(60),
        2 => Some(80),
        3 => Some(120),
        _ => Some(185),
    }
}

/// Numeric contribution for an already specified rune rarity.
/// Negative and addition-overflow inputs are outside the closed domain.
pub fn rune_rarity_fame(rarity: i32) -> Option<i32> {
    if rarity < 0 {
        return None;
    }
    rarity.checked_add(1).map(|value| 6 * value.clamp(1, 4))
}
