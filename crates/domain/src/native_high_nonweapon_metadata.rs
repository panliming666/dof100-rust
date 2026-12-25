//! Read-only source equipment metadata, exact raw levels 70..97 except
//! the existing independent 85/90/95 catalogs. No stage availability,
//! prices, equipment eligibility, or state.

#[path = "native_high_nonweapon_metadata_1.rs"]
mod part1;
#[path = "native_high_nonweapon_metadata_2.rs"]
mod part2;
#[path = "native_high_nonweapon_metadata_3.rs"]
mod part3;
#[path = "native_high_nonweapon_metadata_4.rs"]
mod part4;
#[path = "native_high_nonweapon_metadata_5.rs"]
mod part5;
#[path = "native_high_nonweapon_metadata_6.rs"]
mod part6;
#[path = "native_high_nonweapon_metadata_7.rs"]
mod part7;

pub const SOURCE_ROW_COUNT: usize = 16_917;

type RawRow = (u8, u32, u8, u8);
const PARTS: [&[RawRow]; 7] = [
    part1::ROWS,
    part2::ROWS,
    part3::ROWS,
    part4::ROWS,
    part5::ROWS,
    part6::ROWS,
    part7::ROWS,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HighEquipmentMetadata {
    pub source_level: u8,
    pub item_template: u32,
    pub source_slot: u8,
    pub raw_rarity: u8,
}

fn describe(
    (source_level, item_template, source_slot, raw_rarity): RawRow,
) -> HighEquipmentMetadata {
    HighEquipmentMetadata {
        source_level,
        item_template,
        source_slot,
        raw_rarity,
    }
}

fn source_slices(source_level: u8) -> Option<impl Iterator<Item = &'static [RawRow]>> {
    if !(70..=97).contains(&source_level) || matches!(source_level, 85 | 90 | 95) {
        return None;
    }
    Some(PARTS.into_iter().map(move |part| {
        let start = part.partition_point(|r| r.0 < source_level);
        let end = part.partition_point(|r| r.0 <= source_level);
        &part[start..end]
    }))
}

/// Exact observed count including known empty levels; separately
/// catalogued 85/90/95 and other levels are outside this module.
pub fn source_count(source_level: u8) -> Option<usize> {
    Some(source_slices(source_level)?.map(|part| part.len()).sum())
}

/// Original sorted source rows for the supplied exact level.
pub fn entries(source_level: u8) -> Option<impl Iterator<Item = HighEquipmentMetadata>> {
    Some(
        source_slices(source_level)?
            .flatten()
            .copied()
            .map(describe),
    )
}

/// Unknown templates or other level groups do not fall back.
pub fn metadata(source_level: u8, item_template: u32) -> Option<HighEquipmentMetadata> {
    for part in source_slices(source_level)? {
        if let Ok(index) = part.binary_search_by_key(&item_template, |row| row.1) {
            return Some(describe(part[index]));
        }
    }
    None
}
