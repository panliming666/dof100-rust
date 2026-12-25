//! Source-only raw nonweapon item metadata for exact levels 85, 90 and 95.
//! The original exact level 86 has no row in this scoped intersection.
//! No stage/gameplay availability, equipment eligibility or asset state.

#[path = "native_stage_nonweapon_metadata_85.rs"]
mod level85;
#[path = "native_stage_nonweapon_metadata_90.rs"]
mod level90;
#[path = "native_stage_nonweapon_metadata_95a.rs"]
mod level95a;
#[path = "native_stage_nonweapon_metadata_95b.rs"]
mod level95b;

pub const SOURCE_ROW_COUNT: usize = 11_311;

type RawRow = (u32, u8, u8);
type RawParts = [&'static [RawRow]; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageEquipmentMetadata {
    pub item_template: u32,
    pub source_level: u8,
    pub source_slot: u8,
    pub raw_rarity: u8,
}

fn rows(source_level: u8) -> Option<RawParts> {
    match source_level {
        85 => Some([level85::ROWS, &[]]),
        86 => Some([&[], &[]]),
        90 => Some([level90::ROWS, &[]]),
        95 => Some([level95a::ROWS, level95b::ROWS]),
        _ => None,
    }
}

fn describe(
    source_level: u8,
    (item_template, source_slot, raw_rarity): RawRow,
) -> StageEquipmentMetadata {
    StageEquipmentMetadata {
        item_template,
        source_level,
        source_slot,
        raw_rarity,
    }
}

/// Exact source row count at an audited level, including known zero at 86.
/// Other levels are outside this independent catalog, not empty levels.
pub fn source_count(source_level: u8) -> Option<usize> {
    let parts = rows(source_level)?;
    Some(parts.iter().map(|part| part.len()).sum())
}

/// Read-only original sorted rows, preserving exact requested source level.
/// Level 86 returns an explicitly empty iterator, never rows from level 85.
pub fn entries(source_level: u8) -> Option<impl Iterator<Item = StageEquipmentMetadata>> {
    let [first, second] = rows(source_level)?;
    Some(
        first
            .iter()
            .chain(second)
            .copied()
            .map(move |row| describe(source_level, row)),
    )
}

/// No cross-level fallback or inferred source details.
pub fn metadata(source_level: u8, item_template: u32) -> Option<StageEquipmentMetadata> {
    for part in rows(source_level)? {
        if let Ok(index) = part.binary_search_by_key(&item_template, |row| row.0) {
            return Some(describe(source_level, part[index]));
        }
    }
    None
}
