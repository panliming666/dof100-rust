//! Original medal catalog numeric metadata, read-only.
//! C# medal-daphne.json f05a2150 Flags and equipment-meta.json.gz
//! 232d3b00, described by CharStore.MedalDaphne.cs a31087ba.
//! No gem, offer, effect, equipment or role operation.

pub const SOURCE_ROW_COUNT: usize = 48;

const ROWS: &[(u32, bool, u8, u8)] = &[
    (100380017, false, 50, 0),
    (100380018, false, 50, 1),
    (100380019, false, 50, 2),
    (100380020, false, 50, 3),
    (100380021, false, 50, 0),
    (100380022, false, 50, 0),
    (100380023, false, 50, 0),
    (100380024, false, 50, 0),
    (100380025, false, 50, 0),
    (100380026, false, 50, 1),
    (100380027, false, 50, 1),
    (100380028, false, 50, 1),
    (100380029, false, 50, 1),
    (100380030, false, 50, 1),
    (100380031, false, 50, 2),
    (100380032, false, 50, 2),
    (100380033, false, 50, 2),
    (100380034, false, 50, 2),
    (100380035, false, 50, 2),
    (100380036, false, 50, 2),
    (100380037, false, 50, 2),
    (100380038, false, 50, 3),
    (100380039, false, 50, 3),
    (100380040, false, 50, 3),
    (100380041, false, 50, 3),
    (100380042, false, 50, 3),
    (100380043, false, 50, 3),
    (100380044, false, 50, 3),
    (100380045, false, 50, 3),
    (100380046, false, 50, 3),
    (100380047, false, 50, 3),
    (100380048, false, 50, 3),
    (100380049, false, 50, 3),
    (100380050, false, 50, 3),
    (100380051, false, 50, 6),
    (100380052, false, 50, 6),
    (100380053, false, 50, 6),
    (100380054, false, 50, 6),
    (100380055, false, 50, 6),
    (100380056, false, 50, 6),
    (100380057, false, 50, 6),
    (100380058, false, 50, 6),
    (100380059, false, 50, 6),
    (100380060, false, 50, 6),
    (100380061, false, 50, 6),
    (100380062, false, 50, 6),
    (100380063, false, 50, 6),
    (500380000, true, 17, 6),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MedalMetadata {
    pub item_template: u32,
    /// Raw source Flags value; not an interpreted eligibility flag.
    pub raw_flag: bool,
    pub raw_level: u8,
    pub raw_rarity: u8,
}

fn describe(
    (item_template, raw_flag, raw_level, raw_rarity): (u32, bool, u8, u8),
) -> MedalMetadata {
    MedalMetadata {
        item_template,
        raw_flag,
        raw_level,
        raw_rarity,
    }
}

pub fn entries() -> impl ExactSizeIterator<Item = MedalMetadata> {
    ROWS.iter().copied().map(describe)
}

/// Known source template IDs only. Other categories and unknown IDs
/// do not fall back, and no permission or equipment state is inferred.
pub fn metadata(item_template: u32) -> Option<MedalMetadata> {
    let index = ROWS
        .binary_search_by_key(&item_template, |row| row.0)
        .ok()?;
    Some(describe(ROWS[index]))
}

/// Numeric result of an explicitly observed medal fallback branch.
/// `missing` reports only whether this fallback marks missing; it does not
/// clear or authorize any other observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MedalFameFallback {
    pub points: i32,
    pub missing: bool,
}

/// C# GrowthDungeons.WornFame.cs (f7730e5e), lines 76–78.
/// The caller already established that the fallback branch was reached.
/// Only the raw rarity-to-points value is described here.
pub const fn observed_medal_fame_fallback(rarity: i32) -> MedalFameFallback {
    let points = match rarity {
        0 => 20,
        1 => 40,
        2 => 60,
        3 => 80,
        6 => 100,
        4 => 120,
        _ => 0,
    };
    MedalFameFallback {
        points,
        missing: points == 0,
    }
}
