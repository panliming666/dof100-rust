//! Fixed C# fd72 GameServer.ElfBonuses.cs: source OpalExpAmount.
//! Numeric projection only, with no ring lookup, proof of activity,
//! reward grant, or quest/book/capsule XP calculation.

/// The original monster/clear amount calculation given an already observed
/// source effect flag. Callers must independently establish the actual
/// current effect and legitimate XP event. No future effect is inferred.
pub fn source_opal_dungeon_experience(value: u64, observed_effect: bool) -> u32 {
    let clamped = value.min(u64::from(u32::MAX)) as u32;
    if observed_effect {
        clamped.saturating_mul(2)
    } else {
        clamped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_opal_numeric_cap_and_default_preserve_exact_original_bounds() {
        let half = u64::from(u32::MAX) / 2;
        let cap = u64::from(u32::MAX);
        for (input, inactive, active) in [
            (0, 0, 0),
            (1, 1, 2),
            (half - 1, u32::MAX / 2 - 1, u32::MAX - 3),
            (half, u32::MAX / 2, u32::MAX - 1),
            (half + 1, u32::MAX / 2 + 1, u32::MAX),
            (cap - 1, u32::MAX - 1, u32::MAX),
            (cap, u32::MAX, u32::MAX),
            (cap + 1, u32::MAX, u32::MAX),
            (u64::MAX, u32::MAX, u32::MAX),
        ] {
            assert_eq!(source_opal_dungeon_experience(input, false), inactive);
            assert_eq!(source_opal_dungeon_experience(input, true), active);
        }
    }
}
